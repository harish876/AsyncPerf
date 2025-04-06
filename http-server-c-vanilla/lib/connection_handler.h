#ifndef CONNECTION_HANDLER_H
#define CONNECTION_HANDLER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <sys/socket.h>

typedef enum { COMPLETE, WOULD_BLOCK, ERROR } CONNECTION_STATUS;

typedef struct {
  char method[16];
  char path[1024];
  char body[1024];
  size_t body_length;
} request_info;

typedef enum { STATE_READ, STATE_WRITE, STATE_FLUSH } StateType;

// Tagged union similar to Rust's enum
typedef struct {
  StateType type; // The tag
  union {
    struct {
      uint8_t *buffer;
      size_t capacity;
      size_t bytes_read;
    } read;
    struct {
      uint8_t *response;
      size_t response_length;
      size_t bytes_written;
    } write;
    // Flush has no data
  } data;
} ConnectionState;

// Function to create new connection state
ConnectionState *connection_state_new();

// Function to free connection state
void connection_state_free(ConnectionState *state);

// Find the end of a request (returns position if found, NULL otherwise)
char *find_request_end(const uint8_t *buffer, size_t size);

// Process a complete HTTP request and return a response string
char *process_http_request(const char *request);

#endif // CONNECTION_HANDLER_H