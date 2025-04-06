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
#include <sys/socket.h>
#include <unistd.h>

#define MAX_EVENTS 1024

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

void use_epoll(int server_fd) {
  LOG_INFO("Starting server with epoll");

  // Create epoll instance
  int epoll_fd = epoll_create1(0);
  if (epoll_fd == -1) {
    LOG_ERROR("epoll_create1 failed: %s", strerror(errno));
    return;
  }

  // Set server socket to non-blocking mode
  if (set_non_blocking(server_fd) < 0) {
    LOG_ERROR("Failed to set server socket to non-blocking mode");
    close(epoll_fd);
    return;
  }

  // Add server socket to epoll
  struct epoll_event event = {0};
  event.events = EPOLLIN; // Only interested in read events for accept
  event.data.fd = server_fd;

  if (epoll_ctl(epoll_fd, EPOLL_CTL_ADD, server_fd, &event) == -1) {
    LOG_ERROR("epoll_ctl failed to add server_fd: %s", strerror(errno));
    close(epoll_fd);
    return;
  }

  // Prepare for client connections
  struct epoll_event events[MAX_EVENTS];

  // HashMap equivalent in C for connection states
  ConnectionState *connections[FD_SETSIZE] = {NULL};

  LOG_INFO("Epoll server running on fd %d", server_fd);

  // Main event loop
  while (1) {
    int n = epoll_wait(epoll_fd, events, MAX_EVENTS, -1);
    int completed_fds[MAX_EVENTS];
    int completed_count = 0;

    if (n == -1) {
      if (errno == EINTR) {
        // Interrupted by signal, retry
        continue;
      }
      LOG_ERROR("epoll_wait failed: %s", strerror(errno));
      break;
    }

    for (int i = 0; i < n; i++) {
      int fd = events[i].data.fd;

      if (fd == server_fd) {
        // Accept new connections
        struct sockaddr_in client_addr;
        socklen_t client_addr_len = sizeof(client_addr);

        int client_fd = accept(server_fd, (struct sockaddr *)&client_addr,
                               &client_addr_len);

        if (client_fd == -1) {
          if (errno == EAGAIN || errno == EWOULDBLOCK) {
            // No more connections to accept
            continue;
          } else {
            LOG_ERROR("accept failed: %s", strerror(errno));
            continue;
          }
        }

        // Set new client socket to non-blocking mode
        if (set_non_blocking(client_fd) < 0) {
          LOG_ERROR("Failed to set client socket to non-blocking mode");
          close(client_fd);
          continue;
        }

        // Add client socket to epoll
        struct epoll_event client_event = {0};
        client_event.events =
            EPOLLIN | EPOLLOUT; // Monitor for both read and write
        client_event.data.fd = client_fd;

        if (epoll_ctl(epoll_fd, EPOLL_CTL_ADD, client_fd, &client_event) ==
            -1) {
          LOG_ERROR("epoll_ctl failed to add client_fd: %s", strerror(errno));
          close(client_fd);
          continue;
        }

        // Create new connection state in READ state
        connections[client_fd] = connection_state_new();
        if (!connections[client_fd]) {
          LOG_ERROR("Failed to allocate connection state");
          close(client_fd);
          continue;
        }

        LOG_DEBUG("New client connection on fd %d", client_fd);
      } else {
        // Handle client connection
        if (connections[fd] == NULL) {
          LOG_ERROR("No connection state for fd %d", fd);
          completed_fds[completed_count++] = fd;
          continue;
        }

        // Process the connection based on its current state
        switch (connections[fd]->type) {
        case STATE_READ: {
          if (events[i].events & EPOLLIN) {
            uint8_t temp_buffer[4096];
            ssize_t bytes_read = read(fd, temp_buffer, sizeof(temp_buffer));

            if (bytes_read == 0) {
              // Connection closed by client
              completed_fds[completed_count++] = fd;
              continue;
            } else if (bytes_read < 0) {
              if (errno != EAGAIN && errno != EWOULDBLOCK) {
                LOG_ERROR("Error reading from socket: %s", strerror(errno));
                completed_fds[completed_count++] = fd;
              }
              continue;
            }

            // Ensure buffer has enough capacity
            size_t new_size =
                connections[fd]->data.read.bytes_read + bytes_read;
            if (new_size > connections[fd]->data.read.capacity) {
              size_t new_capacity = connections[fd]->data.read.capacity * 2;
              while (new_capacity < new_size)
                new_capacity *= 2;

              uint8_t *new_buffer =
                  realloc(connections[fd]->data.read.buffer, new_capacity);
              if (!new_buffer) {
                LOG_ERROR("Failed to resize buffer");
                completed_fds[completed_count++] = fd;
                continue;
              }

              connections[fd]->data.read.buffer = new_buffer;
              connections[fd]->data.read.capacity = new_capacity;
            }

            // Append new data to buffer
            memcpy(connections[fd]->data.read.buffer +
                       connections[fd]->data.read.bytes_read,
                   temp_buffer, bytes_read);
            connections[fd]->data.read.bytes_read += bytes_read;

            // Check if we have a complete request
            if (find_request_end(connections[fd]->data.read.buffer,
                                 connections[fd]->data.read.bytes_read)) {
              // Process the request and transition to Write state
              char *request =
                  calloc(connections[fd]->data.read.bytes_read + 1, 1);
              if (!request) {
                LOG_ERROR("Failed to allocate memory for request string");
                completed_fds[completed_count++] = fd;
                continue;
              }

              memcpy(request, connections[fd]->data.read.buffer,
                     connections[fd]->data.read.bytes_read);

              LOG_DEBUG("Got full request: %lu, %s\n", strcspn(request, "\r\n"),
                        request);

              char *response = process_http_request(request);
              free(request);

              // Transition to WRITE state
              free(connections[fd]->data.read.buffer);
              connections[fd]->type = STATE_WRITE;
              connections[fd]->data.write.response = (uint8_t *)response;
              connections[fd]->data.write.response_length = strlen(response);
              connections[fd]->data.write.bytes_written = 0;
            }
          }
          break;
        }

        case STATE_WRITE: {
          if (events[i].events & EPOLLOUT) {
            size_t remaining = connections[fd]->data.write.response_length -
                               connections[fd]->data.write.bytes_written;

            if (remaining == 0) {
              // Nothing left to write, move to FLUSH
              connections[fd]->type = STATE_FLUSH;
              continue;
            }

            uint8_t *data = connections[fd]->data.write.response +
                            connections[fd]->data.write.bytes_written;

            ssize_t bytes_written = write(fd, data, remaining);

            if (bytes_written == 0) {
              // Connection closed
              completed_fds[completed_count++] = fd;
              continue;
            } else if (bytes_written < 0) {
              if (errno != EAGAIN && errno != EWOULDBLOCK) {
                LOG_ERROR("Error writing to socket: %s", strerror(errno));
                completed_fds[completed_count++] = fd;
              }
              continue;
            }

            connections[fd]->data.write.bytes_written += bytes_written;

            // Check if we've written everything
            if (connections[fd]->data.write.bytes_written ==
                connections[fd]->data.write.response_length) {
              // Transition to FLUSH state
              connections[fd]->type = STATE_FLUSH;
            }
          }
          break;
        }

        case STATE_FLUSH: {
          // Free the response buffer
          free(connections[fd]->data.write.response);

          // Reset to READ state to handle next request
          connections[fd]->type = STATE_READ;
          connections[fd]->data.read.buffer = malloc(4096);
          if (!connections[fd]->data.read.buffer) {
            LOG_ERROR("Failed to allocate new read buffer");
            completed_fds[completed_count++] = fd;
            continue;
          }
          connections[fd]->data.read.capacity = 4096;
          connections[fd]->data.read.bytes_read = 0;
          break;
        }
        }
      }
    }

    // Clean up completed connections
    for (int i = 0; i < completed_count; i++) {
      int fd = completed_fds[i];

      // Free connection state
      if (connections[fd]) {
        if (connections[fd]->type == STATE_READ) {
          free(connections[fd]->data.read.buffer);
        } else if (connections[fd]->type == STATE_WRITE) {
          free(connections[fd]->data.write.response);
        }
        free(connections[fd]);
        connections[fd] = NULL;
      }

      // Remove from epoll and close
      struct epoll_event dummy_event = {
          0}; // Event can be NULL in newer kernels
      epoll_ctl(epoll_fd, EPOLL_CTL_DEL, fd, &dummy_event);
      close(fd);

      LOG_DEBUG("Closed connection fd %d", fd);
    }
  }

  // Clean up any remaining connections
  for (int fd = 0; fd < FD_SETSIZE; fd++) {
    if (connections[fd]) {
      if (connections[fd]->type == STATE_READ) {
        free(connections[fd]->data.read.buffer);
      } else if (connections[fd]->type == STATE_WRITE) {
        free(connections[fd]->data.write.response);
      }
      free(connections[fd]);
      close(fd);
    }
  }

  close(epoll_fd);
}