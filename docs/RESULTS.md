## RESULTS

### RESULTS FOR THE JSON ENDPOINT (CUSTOM JSON PARSER)
 - Minimal overhead, very simple JSON parser with only KV extraction, no nested queries and just a single allocation implementation
 - Below is a comparative overview for various implementations

**C vs Rust Vanilla Implementation Comparison:**
![C vs Rust Vanilla Implementation](/results/2025-07-06T22/cjson/cv_vs_rustv/all_metrics_comparison.png)

**C vs Rust Tokio Implementation Comparison:**
![C vs Rust Tokio Implementation](/results/2025-07-06T22/cjson/cv_vs_rust_tokio/all_metrics_comparison.png)

**Rust Vanilla vs Rust Tokio Implementation Comparison:**
![Rust Vanilla vs Rust Tokio](/results/2025-07-06T22/cjson/rust_vs_rust_tokio/all_metrics_comparison.png)

**C HTTPD vs Rust Tokio Implementation Comparison:**
![C HTTPD vs Rust Tokio](/results/2025-07-06T22/cjson/chttpd_vs_rust_tokio/all_metrics_comparison.png)

[Individual Results can be found here](/results/2025-07-06T22/cjson/)


### RESULTS FOR THE ECHO ENDPOINT
 - Minimal overhead, simple string parsing from the URL.
 - Below is a comparative overview for various implementations

**C vs Rust Vanilla Implementation Comparison:**
![C vs Rust Vanilla Implementation](/results/2025-07-06T22/echo/cv_vs_rustv/all_metrics_comparison.png)

**C vs Rust Tokio Implementation Comparison:**
![C vs Rust Tokio Implementation](/results/2025-07-06T22/echo/cv_vs_rust_tokio/all_metrics_comparison.png)

**Rust Vanilla vs Rust Tokio Implementation Comparison:**
![Rust Vanilla vs Rust Tokio](/results/2025-07-06T22/echo/rustv_vs_rust_tokio/all_metrics_comparison.png)

**TODO: C HTTPD vs Rust Tokio Comparison:**

[Individual Results can be found here](/results/2025-07-06T22/echo/)


### PERF COMPARISION
**Performance Analysis Results:**
[Perf Diff File](results/2025-07-06T22/perf_results)

### ✅ DONE:
- Error Graphs are done.
- Running the experiments for more numbers of runs (10) are done (vs previously was 5).
- Integrated a C++ library for the GNU project (libmicrohttpd), although couldn't get epoll to work in that framework, benchmarked it with the next best async option (select).
- Replaced the JSON parsing library with our own implementation. Took some inspiration from one of resources you had sent. (https://gitlab.com/bztsrc/jsonc/-/blob/master/jsonc.c?ref_type=heads) and just made it simple.
- Ran the experiments again for both the echo endpoint and the JSON endpoint and captured both client side latency numbers and perf data.

### 📊 EXPERIMENT SETUP:
- Used a 2CPU core machine with 4GB RAM on ubuntu 24 for this.
- Can provide more detailed insights in the next meet.