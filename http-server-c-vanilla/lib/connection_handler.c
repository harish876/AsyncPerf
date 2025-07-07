#include "connection_handler.h"
#include "logging.c"
#ifdef CUSTOM_JSON
#include "json.c"
#else
#include "yyjson.h"
#endif
#include <ctype.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

/**
 * Find the end of HTTP headers (double CRLF sequence)
 *
 * @param buffer Pointer to the buffer containing the HTTP request
 * @param size Size of the buffer
 * @return Pointer to the end of headers if found, NULL otherwise
 */
char *find_request_end(const uint8_t *buffer, size_t size) {
  // Need at least 4 bytes for \r\n\r\n
  if (size < 4) {
    return NULL;
  }

  // Look for \r\n\r\n sequence
  for (size_t i = 3; i < size; i++) {
    if (buffer[i - 3] == '\r' && buffer[i - 2] == '\n' &&
        buffer[i - 1] == '\r' && buffer[i] == '\n') {

      return (char *)(buffer + i);
    }
  }

  // Not found
  return NULL;
}

/**
 * Process an HTTP request and generate a response
 *
 * @param request String containing the full HTTP request
 * @return Dynamically allocated string containing the HTTP response (must be
 * freed by caller)
 */
char *process_http_request(const char *request) {
  char *response = NULL;
  char method[16] = {0};
  char path[2048] = {0};
  char line_buf[4096] = {0};

  // Parse request line
  char *request_copy = strdup(request);
  if (!request_copy) {
    return strdup("HTTP/1.1 500 Internal Server Error\r\n\r\n");
  }

  char *line = strtok(request_copy, "\r\n");
  if (!line) {
    free(request_copy);
    return strdup("HTTP/1.1 400 Bad Request\r\n\r\n");
  }

  // Extract method and path
  if (sscanf(line, "%15s %2047s", method, path) != 2) {
    free(request_copy);
    return strdup("HTTP/1.1 400 Bad Request\r\n\r\n");
  }

  // Parse headers
  int content_length = 0;
  bool has_json_content_type = false;

  line = strtok(NULL, "\r\n");
  while (line && *line) {
    char field[128] = {0};
    char value[1024] = {0};

    if (sscanf(line, "%127[^:]: %1023[^\r\n]", field, value) == 2) {
      // Convert field to lowercase for case-insensitive comparison
      for (char *p = field; *p; ++p)
        *p = tolower(*p);

      // Look for content-length header
      if (strcasecmp(field, "content-length") == 0) {
        content_length = atoi(value);
      }
      // Look for content-type header
      else if (strcasecmp(field, "content-type") == 0) {
        if (strstr(value, "application/json")) {
          has_json_content_type = true;
        }
      }
    }

    line = strtok(NULL, "\r\n");
  }

  const char *body = strstr(request, "\r\n\r\n");
  if (body) {
    body += 4; // Skip the \r\n\r\n sequence
    LOG_DEBUG("Body in request: %s", body);
  } else {
    body = "";
  }

  if (strcmp(method, "GET") == 0 && strncmp(path, "/echo/", 6) == 0) {
    const char *content = path + 6;
    size_t content_len = strlen(content);

    size_t response_size = content_len + 100; // Size for headers + content
    response = malloc(response_size);
    if (response) {
      snprintf(response, response_size,
               "HTTP/1.1 200 OK\r\n"
               "Content-Type: text/plain\r\n"
               "Content-Length: %zu\r\n"
               "\r\n"
               "%s",
               content_len, content);
    }
  } else if (strcmp(method, "POST") == 0 && strcmp(path, "/json") == 0) {
    if (body && *body) {
#ifdef CUSTOM_JSON
      // Custom JSON implementation
      char *id_str = json_get(body, "id");
      char *value_str = json_get(body, "value");
      if (id_str) {
        uint32_t id = (uint32_t)atoi(id_str);
        //Modify the JSON object
        id++;
        char response_json[256];
        snprintf(response_json, sizeof(response_json),
                 "{\"id\":%u,\"value\":\"%s\"}", id, value_str);

        size_t json_len = strlen(response_json);
        size_t response_size = json_len + 100;
        response = malloc(response_size);
        if (response) {
          snprintf(response, response_size,
                   "HTTP/1.1 200 OK\r\n"
                   "Content-Type: application/json\r\n"
                   "Content-Length: %zu\r\n"
                   "\r\n"
                   "%s",
                   json_len, response_json);
        }
        free(id_str);
        free(value_str);
      } else {
        LOG_ERROR("Failed to parse JSON body: missing id or value fields");
        response = strdup("HTTP/1.1 400 Bad Request\r\n\r\n");
      }
#else
      // Original yyjson implementation
      yyjson_doc *doc = yyjson_read(body, strlen(body), 0);
      if (doc) {
        yyjson_val *root = yyjson_doc_get_root(doc);
        yyjson_val *id_val = yyjson_obj_get(root, "id");
        yyjson_val *value_val = yyjson_obj_get(root, "value");

        if (id_val && yyjson_is_uint(id_val) && value_val &&
            yyjson_is_str(value_val)) {
          // Make a mutable copy and increment id
          yyjson_mut_doc *mut_doc = yyjson_doc_mut_copy(doc, NULL);
          if (mut_doc) {
            yyjson_mut_val *mut_root = yyjson_mut_doc_get_root(mut_doc);
            yyjson_mut_val *mut_id = yyjson_mut_obj_get(mut_root, "id");
            uint64_t id = yyjson_get_uint(id_val);
            id++;
            yyjson_mut_set_uint(mut_id, id);

            // Generate JSON string
            char *json_str = yyjson_mut_write(mut_doc, 0, NULL);
            if (json_str) {
              size_t json_len = strlen(json_str);
              size_t response_size = json_len + 100;
              response = malloc(response_size);
              if (response) {
                snprintf(response, response_size,
                         "HTTP/1.1 200 OK\r\n"
                         "Content-Type: application/json\r\n"
                         "Content-Length: %zu\r\n"
                         "\r\n"
                         "%s",
                         json_len, json_str);
              }
              free(json_str);
            }
            yyjson_mut_doc_free(mut_doc);
          }
        } else {
          LOG_ERROR("Failed to parse JSON body: missing id or value fields");
          response = strdup("HTTP/1.1 400 Bad Request\r\n\r\n");
        }
        yyjson_doc_free(doc);
      } else {
        LOG_ERROR("Failed to parse JSON body: invalid JSON format");
        response = strdup("HTTP/1.1 400 Bad Request\r\n\r\n");
      }
#endif
    } else {
      response = strdup("HTTP/1.1 400 Bad Request\r\n\r\n");
    }
  } else if (strcmp(method, "GET") == 0 && strcmp(path, "/") == 0) {
    response =
        strdup("HTTP/1.1 200 OK\r\nContent-Length: 12\r\n\r\nHello world!");
  } else {
    response = strdup("HTTP/1.1 404 Not Found\r\n\r\n");
  }

  free(request_copy);

  if (!response) {
    return strdup("HTTP/1.1 500 Internal Server Error\r\n\r\n");
  }

  return response;
}

/**
 * Creates a new ConnectionState initialized as a READ state
 * with an empty buffer of default capacity
 *
 * @return Pointer to newly allocated ConnectionState or NULL if allocation
 * failed
 */
ConnectionState *connection_state_new() {
  ConnectionState *state = malloc(sizeof(ConnectionState));
  if (!state) {
    return NULL;
  }

  state->type = STATE_READ;

  const size_t initial_capacity = 4096;
  state->data.read.buffer = malloc(initial_capacity);

  // Check if buffer allocation failed
  if (!state->data.read.buffer) {
    free(state);
    return NULL;
  }

  state->data.read.capacity = initial_capacity;
  state->data.read.bytes_read = 0;

  return state;
}

/**
 * Frees all memory associated with a ConnectionState
 *
 * @param state Pointer to the ConnectionState to free
 */
void connection_state_free(ConnectionState *state) {
  // Check for NULL pointer
  if (!state) {
    return;
  }

  // Free any allocated memory based on current state
  switch (state->type) {
  case STATE_READ:
    if (state->data.read.buffer) {
      free(state->data.read.buffer);
      state->data.read.buffer = NULL;
    }
    break;

  case STATE_WRITE:
    if (state->data.write.response) {
      free(state->data.write.response);
      state->data.write.response = NULL;
    }
    break;

  }

  // Free the state structure itself
  free(state);
}