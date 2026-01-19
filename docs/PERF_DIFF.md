# Performance Analysis: C vs Rust HTTP Server Overhead

## Overview

This document analyzes the performance differences between three HTTP server implementations:
1. **C Vanilla** (`http-server-c-vanilla/`) - Baseline implementation
2. **Rust Vanilla** (`http-server-rust-vanilla/`) - Rust implementation with epoll
3. **Rust Tokio** (`http-server-rust-tokio/`) - Rust implementation with Tokio runtime

## Data Sources

- [Perf Diff](/results/2025-07-06T22/perf_results)
- [C Implementation](/http-server-c-vanilla)
- [Rust Vanilla](/http-server-rust-vanilla/)
- [Rust Tokio](/http-server-rust-tokio/)

## Key Performance Differences

### 1. Memory Allocation Overhead

#### C Implementation
```c
//http-server-c-vanilla/lib/server.c:67-75
uint8_t *new_buffer = realloc(state->data.read.buffer, new_capacity);
if (!new_buffer) {
    LOG_ERROR("Failed to resize buffer");
    return 1;
}
state->data.read.buffer = new_buffer;
state->data.read.capacity = new_capacity;
```

**Perf Results**: `malloc` shows `+1.45%` baseline overhead

#### Rust Implementation
```rust
// http-server-rust-vanilla/src/server.rs:100
buffer.extend_from_slice(&temp_buffer[0..n]);
*bytes_read += n;
```

**Perf Results**: 
- `+0.17%` for `Vec::extend_from_slice`
- `+0.88%` additional overhead for Rust's allocator

**Analysis**: Rust's `Vec<T>` dynamic resizing incurs additional overhead compared to C's direct `realloc` operations.

### 2. String Handling Overhead

#### C Implementation
```c
// http-server-c-vanilla/lib/server.c:95-100
char *request = calloc(state->data.read.bytes_read + 1, 1);
if (!request) {
    LOG_ERROR("Failed to allocate memory for request string");
    return 1;
}
memcpy(request, state->data.read.buffer, state->data.read.bytes_read);
```

#### Rust Implementation
```rust
// http-server-rust-vanilla/src/server.rs:115-116
let request = String::from_utf8_lossy(&buffer[0..*bytes_read]).to_string();
```

**Perf Results**:
- `+0.27%` for `String::from_utf8_lossy`
- `+0.23%` for `core::fmt::write`
- `+0.22%` for string formatting operations

**Analysis**: Rust's UTF-8 validation and string conversion adds significant overhead compared to C's direct memory operations.

### 3. JSON Parsing Performance

#### C Implementation
```c
// http-server-c-vanilla/lib/json.c:15-20
char *json_get(const char *jsonstr, const char *key)
{
    if (!jsonstr || !jsonstr[0] || !key) return NULL;
    
    const unsigned char *c = (const unsigned char*)jsonstr;
    // Direct byte manipulation without UTF-8 validation
```

#### Rust Implementation
```rust
// http-server-rust-vanilla/src/json.rs:35-40
pub fn json_get(jsonstr: &str, key: &str) -> Option<String> {
    if jsonstr.is_empty() || key.is_empty() {
        return None;
    }
    let bytes = jsonstr.as_bytes();
    // UTF-8 validation and String allocations
```

**Perf Results**: `+1.20%` overhead in `json_get` function

**Analysis**: Rust's defensive programming with UTF-8 validation and `String` allocations for each JSON value creates overhead compared to C's direct byte manipulation.

### 4. Connection Tracking Overhead

#### Comments: 
Sole point in the code where the implementations diverge. Since C does not have an inbuilt hash map, the next best solution was to use a an array and index into the necessary file descriptor to simulate an O(1) access. In order to achieve this we have FD size of 1024 and allocate this array for connection tracking.

Rust on the other hand uses its standard hash map implementation for O(1) access into a connection state.

#### C Implementation
```c
// http-server-c-vanilla/lib/server.c:250
ConnectionState *connections[FD_SETSIZE] = {NULL};  // Fixed array
```

#### Rust Implementation
```rust
// http-server-rust-vanilla/src/server.rs:180
let mut connections: HashMap<RawFd, (TcpStream, ConnectionState)> = HashMap::new();
```

**Perf Results**:
- `+0.44%` for `HashMap::insert`
- `+0.36%` for `RawTable::reserve_rehash`
- `+0.75%` for `BuildHasher::hash_one`

**Analysis**: Rust's HashMap operations for connection tracking add overhead compared to C's fixed-size array lookup.

### 5. Network Operations
#### C Implementation
```c
// http-server-c-vanilla/lib/server.c:45-55
ssize_t bytes_read = recv(fd, temp_buffer, sizeof(temp_buffer), 0);
if (bytes_read == 0) {
    connection_closed = 1;
    break;
} else if (bytes_read < 0) {
    if (errno == EAGAIN || errno == EWOULDBLOCK) {
        break;
    }
}
```

#### Rust Implementation
```rust
// http-server-rust-vanilla/src/server.rs:85-95
match connection.read(&mut temp_buffer) {
    Ok(0) => {
        connection_closed = true;
        break;
    }
    Ok(n) => {
        buffer.extend_from_slice(&temp_buffer[0..n]);
        *bytes_read += n;
    }
    Err(ref err) if would_block(err) => break,
    Err(ref err) if interrupted(err) => continue,
    Err(err) => return Err(err),
}
```

**Perf Results**: `+2.04%` for `__send` (baseline C), with additional Rust overhead

**Analysis**: Rust's error handling with `Result<T, E>` and defensive programming adds overhead to network operations.

### 6. Tokio Runtime Overhead

#### Tokio Implementation

#### Comments: 
This implementation is a production grade HTTP server implementation using a third party library using Async Rust. This is added to highlight the overhead of using tokio as an async runtime and does not share code similarities between the Vanilla C and Rust implementations. The application level logic and API endpoints however are the same to be used for client side benchmarking.


```rust
// http-server-rust-tokio/src/main.rs:65-75
tokio::task::spawn(async move {
    if let Err(err) = Http::new()
        .serve_connection(io, service_fn(handle_request))
        .await
    {
        println!("Error serving connection: {:?}", err);
    }
});
```

**Perf Results**:
- `+2.87%` for `hyper::proto::h1::dispatch::Dispatcher::poll_loop`
- `+1.85%` for `hyper::proto::h1::Http1Transaction::parse`
- `+1.24%` for `tokio::runtime::io::driver::Driver::turn`

**Analysis**: Tokio's async runtime and Hyper HTTP parsing add significant abstraction overhead compared to direct epoll usage.

## Detailed Performance Metrics

### Memory Management
| Operation | C Baseline | Rust Vanilla | Rust Tokio |
|-----------|------------|--------------|------------|
| malloc | +1.45% | +0.88% | -0.18% |
| Vec operations | N/A | +0.17% | +0.16% |
| String allocations | N/A | +0.27% | +0.19% |

### String Processing
| Operation | C Baseline | Rust Vanilla | Rust Tokio |
|-----------|------------|--------------|------------|
| to_lowercase | N/A | +0.43% | +0.40% |
| String pattern matching | N/A | +0.31% | +0.32% |
| UTF-8 validation | N/A | +0.27% | +0.23% |

### JSON Parsing
| Operation | C Baseline | Rust Vanilla | Rust Tokio |
|-----------|------------|--------------|------------|
| json_get | +0.55% | +1.20% | +1.04% |
| String operations | N/A | +0.25% | +0.20% |

### Network Operations
| Operation | C Baseline | Rust Vanilla | Rust Tokio |
|-----------|------------|--------------|------------|
| __send | +2.04% | +1.69% | +1.13% |
| epoll_ctl | +3.57% | +0.39% | -3.46% |
| epoll_wait | +1.27% | +0.03% | -0.50% |

## Code Differences Identified (User Space Differences)

### String Processing
 - Rust `String` data structure provides guarantee of valid UTF-8 encoding and hence the key difference between using `char *str` in C and `String` in rust could be these safety checks. 
 - We run into the same issue with our custom JSON parser written in rust. The use of `String::from_utf8_lossy(&bytes[value_start..i]).to_string()` enforces UTF-8 validations, thereby adding overhead for our Rust Implementation. [Reference](/http-server-rust-vanilla/src/json.rs)
 - **Solution**: 
     - Approach is use of `&[u8]` slices instead of UTF-8 validation where possible. 
     - Use of  `Cow<str>` to avoid unnecessary allocations

### Connection Tracking
- Fundamental implementation difference using 2 different data structures. 
- **Solution**: Modify rust implementation to use a fixed size array. `Vec` with capacity hints for container use

## Conclusion

The main performance overhead in Rust implementations comes from:

1. **Safety guarantees**: Bounds checking, UTF-8 validation.
2. **Memory management**: Dynamic allocations (use of `Vec` and `String` containers) and string operations
3. **Abstraction layers**: HashMap vs arrays, Result types, and async runtime overhead


## References

- **Perf Data**: `results/2025-07-06T22/perf_results`
- **C Implementation**: `http-server-c-vanilla/`
- **Rust Vanilla**: `http-server-rust-vanilla/`
- **Rust Tokio**: `http-server-rust-tokio/`
- **Analysis Date**: July 7, 2025
