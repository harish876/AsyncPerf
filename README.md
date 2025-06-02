# HTTP Server Performance Comparison

A performance comparison between C and Rust HTTP servers using epoll for async I/O.

## Table of Contents
- [Implementation Details](#implementation-details)
  - [Server Architecture](#server-architecture)
  - [Key Features](#key-features)
  - [Implementation References](#implementation-references)
- [Setup Instructions](#setup-instructions)
  - [Prerequisites](#prerequisites)
  - [Server Setup](#server-setup)
    - [C Server](#c-server)
    - [Rust Server](#rust-server)
  - [Client Setup](#client-setup)
- [Benchmarking](#benchmarking)
  - [Configuration](#configuration)
  - [Analysis Tools](#analysis-tools)
- [Results](#results)
- [Known Issues](#known-issues)
- [Next Steps](#next-steps)
- [TODOS](#todos)

## Implementation Details

### Server Architecture
- Both implementations use epoll in edge-triggered (EPOLLET) mode for efficient I/O
- Single-threaded event loop design
- Non-blocking I/O with read-until-would-block pattern
- State machine for connection handling (Read → Write → Read)

### Key Features
- Edge-triggered epoll for efficient event notification
- Non-blocking socket operations
- Proper handling of partial reads/writes
- Connection state management
- HTTP request parsing and response generation

### Implementation References
- [MIO Example](https://github.com/tokio-rs/mio/blob/master/examples/tcp_server.rs) - Base pattern for Rust implementation
- [epoll man page](https://man7.org/linux/man-pages/man7/epoll.7.html) - Core epoll documentation
- [Edge vs Level Triggered](https://eklitzke.org/edge-triggered-epoll) - Explanation of edge-triggered mode

## Setup Instructions

### Prerequisites
- Docker
- Python 3.x
- `drill` HTTP benchmarking tool

### Server Setup

#### C Server
1. Build the server:
```bash
docker build -t http-server/c -f ./docker/Dockerfile.c.server .
```

2. Run the server (pinned to CPU 0):
```bash
docker run --cpuset-cpus="0" \
  --privileged \
  --security-opt seccomp=unconfined \
  -p 4221:4221 \
  -v $(pwd)/results:/app/results \
  -e PROFILING_DURATION=120 \
  http-server/c
```

#### Rust Server
1. Build the server:
```bash
docker build -t http-server/rust -f ./docker/Dockerfile.rust.server .
```

2. Run the server (pinned to CPU 0):
```bash
docker run --cpuset-cpus="0" \
  --privileged \
  --security-opt seccomp=unconfined \
  -p 4221:4221 \
  -v $(pwd)/results:/app/results \
  -e PROFILING_DURATION=120 \
  http-server/rust
```

### Client Setup

1. Build the client:
```bash
docker build --build-arg ENDPOINT=json -t http-server/client -f docker/Dockerfile.client .
```

2. Run benchmarks for JSON endpoint:
```bash
# C Server
docker run --network="host" --cpuset-cpus="1" -v "$(pwd)/results:/app/results" http-server/client \
  --tags json --out /app/results/benchmark_c_json_results.json \
  --config-dir /app/scripts/drill/config --runs 3 --delay 5

# Rust Server
docker run --network="host" --cpuset-cpus="1" -v "$(pwd)/results:/app/results" http-server/client \
  --tags json --out /app/results/benchmark_rust_json_results.json \
  --config-dir /app/scripts/drill/config --runs 3 --delay 5
```

3. Run benchmarks for ECHO endpoint:
```bash
# C Server
docker run --network="host" --cpuset-cpus="1" -v "$(pwd)/results:/app/results" http-server/client \
  --tags echo --out /app/results/benchmark_c_echo_results.json \
  --config-dir /app/scripts/drill/config --runs 3 --delay 5

# Rust Server
docker run --network="host" --cpuset-cpus="1" -v "$(pwd)/results:/app/results" http-server/client \
  --tags echo --out /app/results/benchmark_rust_echo_results.json \
  --config-dir /app/scripts/drill/config --runs 3 --delay 5
```

## Benchmarking

### Configuration
- Server pinned to CPU 0
- Client pinned to CPU 1
- Three concurrency levels: 250, 500, 1000 connections
- 3 runs per configuration with 5-second delays
- Results stored in `/app/results`

### Analysis Tools
1. **All-in-one comparison**:
```bash
python3 scripts/drill/diff.py ./results/benchmark_c_json_results.json ./results/benchmark_rust_json_results.json \
  --all-in-one --output-dir ./results/json
```

2. **Individual metrics comparison**:
```bash
python3 scripts/drill/diff.py ./results/benchmark_c_json_results.json ./results/benchmark_rust_json_results.json \
  --individual --output-dir ./results/json
```

## Results

### Strace Stuff

#### Strace Logs
- [C Server Strace Log](/results/c_strace.log)
- [Rust Server Strace Log](/results/rust_strace.log)
- [Strace Comparison Analysis](/results/strace_diff.md)

#### Key Findings
1. **Connection Handling**:
   - C uses `accept()` with manual non-blocking setup
   - Rust uses `accept4()` with `SOCK_CLOEXEC` for automatic fd cleanup

2. **Epoll Modes**:
   - C: Edge-triggered (`EPOLLET`)
   - Rust: Level-triggered

3. **Write Operations**:
   - C: `write()`
   - Rust: `sendto()` with `MSG_NOSIGNAL`

4. **Non-blocking Setup**:
   - C: `fcntl(F_SETFL, O_NONBLOCK)`
   - Rust: `ioctl(FIONBIO)`

For detailed analysis of system calls and their implications, see [Strace Comparison Analysis](/results/strace_diff.md).


### Graphs
![Client Comparison](/results/json/all_metrics_comparison.png)
*Figure: 4-in-1 visualization showing key performance metrics comparing C and Rust implementations*

![C Perf Report](/results/c_json_vanilla_report.png)
*C Perf Report*

![Rust Perf Report](/results/rust_json_vanilla_report.png)
*Rust Perf Report*

## Known Issues
1. Naive implementation stalls for POST requests using epoll
2. Flamegraph generation with perf and bcc ebpf profiler requires custom modifications
3. Using `kout/not-perf` GitHub library for flamegraph generation

## Next Steps
1. Structure results more systematically
2. Debug issues in native implementation
3. Implement CPU-intensive endpoint for computational performance comparison
4. Add compression (zlib) testing to evaluate I/O with computation

## TODOS
 - Perf -g flag
 - remove cooldown
 - localhost perfing
 - measure 1 run / 1 request (30 seconds)
 - CPU/memory usage
 - Move to MIO-Rust libuv/libevent-C
 - Clang/LLVM 1.61
 - ```RelWithDebInfo	-O2 -g -DNDEBUG	Good     optimization with debug info```
 - 10 runs, error bars, without docker container, disabling runtime checks, alex's microbenchmarks
 - strace, ntrace
 - list of questions