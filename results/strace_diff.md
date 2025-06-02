# Strace Comparison: C vs Rust HTTP Server

## System Call Differences

### 1. Connection Acceptance
- **C Implementation**:
  ```c
  accept(3, {sa_family=AF_INET, sin_port=htons(50979), ...}, [16]) = 5
  fcntl(5, F_SETFL, O_RDWR|O_NONBLOCK) = 0
  ```
- **Rust Implementation**:
  ```rust
  accept4(3, {sa_family=AF_INET, sin_port=htons(52030), ...}, [128 => 16], SOCK_CLOEXEC) = 5
  ioctl(5, FIONBIO, [1]) = 0
  ```
- **Key Differences**:
  - Rust uses `accept4` with `SOCK_CLOEXEC` for automatic fd cleanup
  - Rust uses `ioctl(FIONBIO)` for non-blocking mode
  - C uses `accept` followed by `fcntl` for non-blocking mode
  - Rust's approach is more atomic and safer

### 2. Epoll Event Types
- **C Implementation**:
  ```c
  epoll_ctl(4, EPOLL_CTL_ADD, 5, {events=EPOLLIN|EPOLLET, data={u32=5, u64=5}})
  ```
- **Rust Implementation**:
  ```rust
  epoll_ctl(4, EPOLL_CTL_ADD, 5, {events=EPOLLIN|EPOLLET, data={u32=5, u64=5}})
  ```
- **Key Difference**: Both use edge-triggered mode (`EPOLLET`), contrary to previous analysis

### 3. Write Operations
- **C Implementation**:
  ```c
  write(5, "HTTP/1.1 200 OK\r\nContent-Type: a"..., 97) = 97
  ```
- **Rust Implementation**:
  ```rust
  sendto(5, "HTTP/1.1 200 OK\r\nContent-Type: a"..., 97, MSG_NOSIGNAL, NULL, 0) = 97
  ```
- **Key Differences**:
  - Rust uses `sendto` with `MSG_NOSIGNAL` to prevent SIGPIPE signals
  - C uses simple `write` which may generate SIGPIPE
  - Rust's approach is more robust for network programming

### 4. Socket Creation
- **C Implementation**:
  ```c
  socket(AF_INET, SOCK_STREAM, IPPROTO_IP) = 3
  ```
- **Rust Implementation**:
  ```rust
  socket(AF_INET, SOCK_STREAM|SOCK_CLOEXEC, IPPROTO_IP) = 3
  ```
- **Key Difference**: Rust sets `SOCK_CLOEXEC` at socket creation time

## Implementation Implications

1. **Connection Management**:
   - C: Fixed-size array with file descriptors as indices
   - Rust: Dynamic HashMap with tokens as keys
   - Impact: Rust can handle more concurrent connections

2. **Event Handling**:
   - Both use edge-triggered mode
   - Both handle partial reads/writes
   - Impact: Similar performance characteristics under load

3. **Error Handling**:
   - C: Basic error handling with errno checks
   - Rust: More robust with automatic fd cleanup and signal handling
   - Impact: Rust has better resource management

4. **Memory Management**:
   - C: Manual memory management
   - Rust: Automatic memory management with more setup
   - Impact: Rust has more initialization overhead but safer memory handling

## Performance Considerations

1. **System Call Overhead**:
   - C: Fewer system calls during initialization
   - Rust: More setup calls but better safety guarantees
   - Impact: Rust has higher initialization cost but better runtime safety

2. **Connection Scaling**:
   - C: Limited by FD_SETSIZE (1024)
   - Rust: Limited only by system resources
   - Impact: Rust can handle more concurrent connections

3. **Event Processing**:
   - Both use edge-triggered mode
   - Both handle events similarly
   - Impact: Similar performance characteristics

4. **Resource Cleanup**:
   - C: Manual cleanup required
   - Rust: Automatic cleanup with `SOCK_CLOEXEC`
   - Impact: Rust has better resource management

## Recommendations

1. **C Implementation Improvements**:
   - Use `accept4` with `SOCK_CLOEXEC`
   - Consider using `MSG_NOSIGNAL` with `sendto`
   - Implement dynamic connection storage

2. **Rust Implementation Strengths**:
   - Better resource management
   - More robust error handling
   - Better scalability

3. **Common Optimizations**:
   - Both could benefit from connection pooling
   - Both could implement keep-alive connections
   - Both could add request pipelining support
