#define _GNU_SOURCE
#include "server.h"
#include "connection_handler.h"
#include "logging.c"
#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <unistd.h>

#define MAX_EVENTS 4096 // we use a hash map in rust, so we dont know the size of that

int set_non_blocking(int fd) {
  int flags = fcntl(fd, F_GETFL, 0);
  if (flags == -1) {
    LOG_ERROR("fcntl F_GETFL failed: %s", strerror(errno));
    return -1;
  }

  if (fcntl(fd, F_SETFL, flags | O_NONBLOCK) == -1) {
    LOG_ERROR("fcntl F_SETFL failed: %s", strerror(errno));
    return -1;
  }

  return 0;
}

//Todo: Rust still uses this. C implementation is not working.
int set_non_blocking_with_rust_settings(int fd) {
  if (ioctl(fd, FIONBIO, 1) == -1) {
    LOG_ERROR("ioctl FIONBIO failed: %s", strerror(errno));
    return -1;
  }
  return 0;
}

// Returns 1 if connection should be closed, 0 otherwise
int handle_connection_event(int epoll_fd, int fd, ConnectionState *state, struct epoll_event *event) {
  switch (state->type) {
  case STATE_READ: {
    if (!(event->events & EPOLLIN)) {
      return 0;
    }

    int connection_closed = 0;
    int done_reading = 0;

    while (1) {
      uint8_t temp_buffer[4096];
      ssize_t bytes_read = recv(fd, temp_buffer, sizeof(temp_buffer), 0);

      if (bytes_read == 0) {
        connection_closed = 1;
        break;
      } else if (bytes_read < 0) {
        if (errno == EAGAIN || errno == EWOULDBLOCK) {
          break;
        } else if (errno == EINTR) {
          continue;
        } else {
          LOG_ERROR("Error reading from socket: %s", strerror(errno));
          return 1;
        }
      }

      size_t new_size = state->data.read.bytes_read + bytes_read;
      if (new_size > state->data.read.capacity) {
        size_t new_capacity = state->data.read.capacity * 2;
        while (new_capacity < new_size)
          new_capacity *= 2;

        uint8_t *new_buffer = realloc(state->data.read.buffer, new_capacity);
        if (!new_buffer) {
          LOG_ERROR("Failed to resize buffer");
          return 1;
        }

        state->data.read.buffer = new_buffer;
        state->data.read.capacity = new_capacity;
      }

      memcpy(state->data.read.buffer + state->data.read.bytes_read,
             temp_buffer, bytes_read);
      state->data.read.bytes_read += bytes_read;

      if (find_request_end(state->data.read.buffer,
                          state->data.read.bytes_read)) {
        done_reading = 1;
        break;
      }
    }

    if (connection_closed) {
      LOG_DEBUG("Connection closed");
      return 1;
    }

    if (done_reading) {
      char *request = calloc(state->data.read.bytes_read + 1, 1);
      if (!request) {
        LOG_ERROR("Failed to allocate memory for request string");
        return 1;
      }

      memcpy(request, state->data.read.buffer,
             state->data.read.bytes_read);

      LOG_DEBUG("Got full request: %lu, %s\n", strcspn(request, "\r\n"),
                request);

      char *response = process_http_request(request);
      free(request);

      free(state->data.read.buffer);
      state->type = STATE_WRITE;
      state->data.write.response = (uint8_t *)response;
      state->data.write.response_length = strlen(response);
      state->data.write.bytes_written = 0;

      // Switch to writable interest
      struct epoll_event write_event = {0};
      write_event.events = EPOLLOUT | EPOLLET;
      write_event.data.fd = fd;
      if (epoll_ctl(epoll_fd, EPOLL_CTL_MOD, fd, &write_event) == -1) {
        LOG_ERROR("Failed to modify interest to writable: %s", strerror(errno));
        return 1;
      }
    }
    break;
  }

  case STATE_WRITE: {
    if (!(event->events & EPOLLOUT)) {
      return 0;
    }

    size_t remaining = state->data.write.response_length -
                      state->data.write.bytes_written;

    if (remaining == 0) {
      struct epoll_event read_event = {0};
      read_event.events = EPOLLIN | EPOLLET;
      read_event.data.fd = fd;
      if (epoll_ctl(epoll_fd, EPOLL_CTL_MOD, fd, &read_event) == -1) {
        LOG_ERROR("Failed to modify interest to readable: %s", strerror(errno));
        return 1;
      }

      free(state->data.write.response);
      state->type = STATE_READ;
      state->data.read.buffer = malloc(4096);
      if (!state->data.read.buffer) {
        LOG_ERROR("Failed to allocate new read buffer");
        return 1;
      }
      state->data.read.capacity = 4096;
      state->data.read.bytes_read = 0;
      return 0;
    }

    uint8_t *data = state->data.write.response +
                   state->data.write.bytes_written;

    ssize_t bytes_written = write(fd, data, remaining);

    if (bytes_written == 0) {
      return 1;
    } else if (bytes_written < 0) {
      if (errno == EAGAIN || errno == EWOULDBLOCK) {
        LOG_DEBUG("Write would block");
        return 0;
      } else if (errno == EINTR) {
        return handle_connection_event(epoll_fd, fd, state, event);
      } else {
        LOG_ERROR("Error writing to socket: %s", strerror(errno));
        return 1;
      }
    }

    state->data.write.bytes_written += bytes_written;
    LOG_DEBUG("Wrote %zd bytes, total: %zu", bytes_written, state->data.write.bytes_written);

    if (state->data.write.bytes_written == state->data.write.response_length) {
      LOG_DEBUG("Full response written");
      // Switch back to readable interest
      struct epoll_event read_event = {0};
      read_event.events = EPOLLIN | EPOLLET;
      read_event.data.fd = fd;
      if (epoll_ctl(epoll_fd, EPOLL_CTL_MOD, fd, &read_event) == -1) {
        LOG_ERROR("Failed to modify interest to readable: %s", strerror(errno));
        return 1;
      }

      free(state->data.write.response);
      state->type = STATE_READ;
      state->data.read.buffer = malloc(4096);
      if (!state->data.read.buffer) {
        LOG_ERROR("Failed to allocate new read buffer");
        return 1;
      }
      state->data.read.capacity = 4096;
      state->data.read.bytes_read = 0;
    }
    break;
  }
  }
  return 0;
}

void use_epoll(int server_fd) {
  LOG_INFO("Starting server with epoll");

  int epoll_fd = epoll_create1(0);
  if (epoll_fd == -1) {
    LOG_ERROR("epoll_create1 failed: %s", strerror(errno));
    return;
  }

  if (set_non_blocking(server_fd) < 0) {
    LOG_ERROR("Failed to set server socket to non-blocking mode");
    close(epoll_fd);
    return;
  }

  struct epoll_event event = {0};
  event.events = EPOLLIN | EPOLLET;
  event.data.fd = server_fd;

  if (epoll_ctl(epoll_fd, EPOLL_CTL_ADD, server_fd, &event) == -1) {
    LOG_ERROR("epoll_ctl failed to add server_fd: %s", strerror(errno));
    close(epoll_fd);
    return;
  }

  struct epoll_event events[MAX_EVENTS];
  ConnectionState *connections[FD_SETSIZE] = {NULL};

  while (1) {
    int n = epoll_wait(epoll_fd, events, MAX_EVENTS, -1);
    int completed_fds[MAX_EVENTS];
    int completed_count = 0;

    if (n == -1) {
      if (errno == EINTR) {
        continue;
      }
      LOG_ERROR("epoll_wait failed: %s", strerror(errno));
      break;
    }

    for (int i = 0; i < n; i++) {
      int fd = events[i].data.fd;

      if (fd == server_fd) {
        while (1) {
          struct sockaddr_in client_addr;
          socklen_t client_addr_len = sizeof(client_addr);
          int client_fd = accept(server_fd, (struct sockaddr *)&client_addr,
                               &client_addr_len);

          // int client_fd = accept4(server_fd, (struct sockaddr *)&client_addr,
          //                      &client_addr_len, SOCK_CLOEXEC);

          if (client_fd == -1) {
            if (errno == EAGAIN || errno == EWOULDBLOCK) {
              break;
            } else {
              LOG_ERROR("accept failed: %s", strerror(errno));
              break;
            }
          }

          if (set_non_blocking(client_fd) < 0) {
            LOG_ERROR("Failed to set client socket to non-blocking mode");
            close(client_fd);
            continue;
          }

          struct epoll_event client_event = {0};
          client_event.events = EPOLLIN | EPOLLET;
          client_event.data.fd = client_fd;

          if (epoll_ctl(epoll_fd, EPOLL_CTL_ADD, client_fd, &client_event) == -1) {
            LOG_ERROR("epoll_ctl failed to add client_fd: %s", strerror(errno));
            close(client_fd);
            continue;
          }

          connections[client_fd] = connection_state_new();
          if (!connections[client_fd]) {
            LOG_ERROR("Failed to allocate connection state");
            close(client_fd);
            continue;
          }

          LOG_DEBUG("New client connection on fd %d", client_fd);
        }
      } else {
        if (connections[fd] == NULL) {
          LOG_ERROR("No connection state for fd %d", fd);
          completed_fds[completed_count++] = fd;
          continue;
        }

        if (handle_connection_event(epoll_fd, fd, connections[fd], &events[i])) {
          completed_fds[completed_count++] = fd;
        }
      }
    }

    for (int i = 0; i < completed_count; i++) {
      int fd = completed_fds[i];
      struct epoll_event dummy_event = {0};
      if (epoll_ctl(epoll_fd, EPOLL_CTL_DEL, fd, &dummy_event) == -1) {
        LOG_ERROR("Failed to remove fd %d from epoll: %s", fd, strerror(errno));
      }
      if (connections[fd]) {
        if (connections[fd]->type == STATE_READ) {
          free(connections[fd]->data.read.buffer);
        } else if (connections[fd]->type == STATE_WRITE) {
          free(connections[fd]->data.write.response);
        }
        free(connections[fd]);
        connections[fd] = NULL;
      }
      close(fd);
      LOG_DEBUG("Closed connection fd %d", fd);
    }
  }

  close(epoll_fd);
}