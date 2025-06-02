# Strace Comparison: C vs Rust HTTP Server

## System Call Differences

### 1. Connection Acceptance
- **C Implementation**:
  ```c
  fcntl(5, F_SETFL, O_RDWR|O_NONBLOCK) = 0
  accept(3, {sa_family=AF_INET, sin_port=htons(50979), ...}, [16]) = 5
  ```
- **Rust Implementation**:
  ```rust
  accept4(3, {sa_family=AF_INET, sin_port=htons(51065), ...}, [128 => 16], SOCK_CLOEXEC) = 5
  ```
- **Key Difference**: Rust uses `accept4` with `SOCK_CLOEXEC` flag for automatic fd cleanup

### 2. Epoll Event Types
- **C Implementation**:
  ```c
  epoll_ctl(4, EPOLL_CTL_ADD, 5, {events=EPOLLIN|EPOLLET, data={u32=5, u64=5}})
  ```
- **Rust Implementation**:
  ```rust
  epoll_ctl(4, EPOLL_CTL_ADD, 5, {events=EPOLLIN, data={u32=5, u64=5}})
  ```
- **Key Difference**: C uses edge-triggered mode (`EPOLLET`) while Rust uses level-triggered

### 3. Write Operations
- **C Implementation**:
  ```c
  write(5, "HTTP/1.1 200 OK\r\nContent-Type: a"..., 97) = 97
  ```
- **Rust Implementation**:
  ```rust
  sendto(5, "HTTP/1.1 200 OK\r\nContent-Type: a"..., 97, MSG_NOSIGNAL, NULL, 0) = 97
  ```
- **Key Difference**: Rust uses `sendto` with `MSG_NOSIGNAL` to prevent SIGPIPE signals

### 4. Non-blocking Setup
- **C Implementation**:
  ```c
  fcntl(5, F_SETFL, O_RDWR|O_NONBLOCK) = 0
  ```
- **Rust Implementation**:
  ```rust
  ioctl(5, FIONBIO, 1) = 0 
  // Tried out ioctl in C implementation, getting an error. Reference here [http-server-c-vanilla/lib/server.c]
  ```
- **Key Difference**: Different system calls for setting non-blocking mode

## Implementation Implications

1. **Connection Management**:
   - C: Fixed-size array with file descriptors as indices
   - Rust: Dynamic HashMap with tokens as keys
   - Impact: Rust can handle more concurrent connections

2. **Event Handling**:
   - C: Edge-triggered requires careful handling of partial reads/writes
   - Rust: Level-triggered is simpler but might be less efficient
   - Impact: Different performance characteristics under load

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

2. **Connection Scaling**:
   - C: Limited by FD_SETSIZE (1024)
   - Rust: Limited only by system resources

3. **Event Processing**:
   - C: Edge-triggered might be more efficient for high-load scenarios
   - Rust: Level-triggered might be more predictable
