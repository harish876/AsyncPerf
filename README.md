## Project Update

### Methodology
1. For a simple echo endpoint:
   1. Used `taskset` to pin process to one CPU core.
   2. Used `epoll`, i.e., async I/O, as the mode for benchmarking C and Rust.
   3. Used `htop` on a corresponding tab to check CPU usage.
   4. Ran `perf` recording and recorded about 38K samples.
   5. On the client side, used 3 runs of 10K requests spaced by 20 seconds for concurrent connections in (250, 500, 750).
   6. Used a Python script to extract and calculate the mean of medians of the 3 runs and compare it over 3 concurrency levels.

### Progress
1. Done: Spent some time getting the test client and testing methodology set up.
2. Done: JSON endpoint to measure serialisation/deserialisation cost
3. Done: Established robust benchmarking infrastructure with `drill` and custom Python scripts
4. Done: Created comprehensive visualization tools for performance comparison
5. TODO: Next step is implementing `zlib` and JSON parsing, along with an endpoint that performs heavy CPU computation.

## Benchmarking Infrastructure

### Enhanced Benchmarking Methodology
1. Created a structured benchmarking system using `drill` for HTTP load testing
2. Developed three configuration profiles with different concurrency levels:
   - config1: 250 concurrent connections
   - config2: 500 concurrent connections 
   - config3: 1000 concurrent connections
3. Each test configuration runs 5 times to ensure statistical significance
4. Results are automatically averaged across runs to reduce variance
5. Comprehensive metrics are collected for each test:
   - Requests per second (throughput)
   - Response time statistics (median, average)
   - Percentile measurements (90th, 95th, 98th, 99th)

### Custom Analysis Tools
1. **Benchmark Runner (`bench.py`)**: Automates running tests across multiple configurations
2. **Results Comparator (`diff.py`)**: Generates side-by-side visualizations comparing implementations
3. **Performance Dashboard**: Generates 4-in-1 visualization charts showing key metrics together

![All Metrics Comparison](/results/json/all_metrics_comparison.png)
*Figure: 4-in-1 visualization showing key performance metrics comparing C and Rust implementations*

## Challenges
1. Naive implementation stalls for post request using epoll. Works with postman but stalls during benchmarking.
2. Used standard low level libraries for both C and Rust which both rely on epoll:
   - `tokio` + `hyper` for Rust
   - `libmicrohttpd` GNU extension for C
   - While not a perfect apples-to-apples comparison, both use epoll for async I/O configured with a single thread.
3. Using perf and bcc ebpf profiler proved difficult for generating flamegraphs. Documentation examples did not work as expected.
4. Used `kout/not-perf` GitHub library for flamegraph generation with custom modifications.

# Commands
### Build C Server

```
docker build -t http-server/c -f ./docker/Dockerfile.c.server .
```

### Run C Server
```
   docker run --cpuset-cpus="0" \
     --privileged \
     --security-opt seccomp=unconfined \
     -p 4221:4221 \
     -v $(pwd)/results:/app/results \
     -e PROFILING_DURATION=120 \
     http-server/c
```
--------------------------------------

### Build Rust Server

```
docker build -t http-server/rust -f ./docker/Dockerfile.rust.server .
```

### Run Rust Server
```
docker run --cpuset-cpus="0" \
  --privileged \
  --security-opt seccomp=unconfined \
  -p 4221:4221 \
  -v $(pwd)/results:/app/results \
  -e PROFILING_DURATION=120 \
  http-server/rust 
```

### Build Client
```
docker build --build-arg ENDPOINT=json -t http-server/client -f docker/Dockerfile.client .
```

### Run C Client For JSON Endpoint
```
docker run --network="host" --cpuset-cpus="1" -v "$(pwd)/results:/app/results" http-server/client\
  --tags json --out /app/results/benchmark_c_json_results.json --config-dir /app/scripts/drill/config --runs 3 --delay 5
```

### Run C Client For ECHO Endpoint
```
docker run --network="host" --cpuset-cpus="1" -v "$(pwd)/results:/app/results" http-server/client\
  --tags echo --out /app/results/benchmark_c_echo_results.json --config-dir /app/scripts/drill/config --runs 3 --delay 5
```

## Run Rust Client For JSON Endpoint
```
docker run --network="host" --cpuset-cpus="1" -v "$(pwd)/results:/app/results" http-server/client\
  --tags json --out /app/results/benchmark_rust_json_results.json --config-dir /app/scripts/drill/config --runs 3 --delay 5
```

## Run Rust Client For ECHO Endpoint
```
docker run --network="host" --cpuset-cpus="1" -v "$(pwd)/results:/app/results" http-server/client\
  --tags echo --out /app/results/benchmark_rust_echo_results.json --config-dir /app/scripts/drill/config --runs 3 --delay 5
```

### Run Client comparsion - All in One
```
python3 scripts/drill/diff.py ./results/benchmark_c_json_results.json ./results/benchmark_rust_json_results.json --all-in-one --output-dir ./results/json
```

### Run Client comparsion - Individual
```
python3 scripts/drill/diff.py ./results/benchmark_c_json_results.json ./results/benchmark_rust_json_results.json --individual --output-dir ./results/json
```

## Perf Commands
```
perf record -e cycles,instructions,tx_packets,cache-references,cache-misses,branch-instructions,branch-misses,rx_packets,tx_bytes,rx_bytes --filter "cpu == 0" --timeout 120000 -g ./http_server
```


## Next Steps
1. Structure results more systematically
2. Debug issues in native implementation
3. Implement a CPU-intensive endpoint to compare computational performance
4. Add compression (zlib) testing to evaluate I/O with computation

## Markers
 - Perf -g flag
 - remove cooldown
 - localhost perfing
 - measure 1 run / 1 request (30 seconds)
 - CPU/memory usage
 - Move to MIO-Rust libuv/libevent-C
 - Clang/LLVM 1.61
 - ```RelWithDebInfo	-O2 -g -DNDEBUG	Good     optimization with debug info```
 - 10 runs, error bars, without docker container, disabling runtime checks, alex's microbenchmarks