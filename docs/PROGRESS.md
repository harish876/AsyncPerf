## Flag Difference between C and Rust 
 - C:  [Trace Log](/results/rust_strace.log)
 - Rust: [Trace Log](/results/rust_strace.log)
 - Diff Summary: [Summary](/results/strace_diff.md)
 - Date of Completion: June 2nd, 2025


## Perf Difference between C and Rust 
 - Performance difference carried out using perf CLI: [Perf Diff File](results/2025-07-06T22/perf_results)
 - [Perf Diff]

## Progress Milestones

### **Date: August 7, 2025**

### **Date: July 7, 2025**

### **Completed Tasks**

#### Minor Achievements:
- **Error Graphs** - Successfully completed
- **Extended Experiments** - Increased from 5 to 10 runs for better statistical significance

#### Major Achievements:

1. **C++ Library Integration**
   - Successfully integrated GNU project's **libmicrohttpd** library
   - Note: epoll couldn't be configured, but implemented next-best async option (select)
   - Benchmarking completed with the async select implementation

2. **Custom JSON Parser Implementation**
   - Replaced external JSON parsing library with our own implementation
   - Inspired by: [jsonc.c from bztsrc](https://gitlab.com/bztsrc/jsonc/-/blob/master/jsonc.c?ref_type=heads)
   - Simplified and optimized for our specific use case

3. **Comprehensive Testing**
   - **Echo Endpoint** - Full benchmarking completed
   - **JSON Endpoint** - Full benchmarking completed
   - **Metrics Captured:**
     - Client-side latency numbers
     - Performance (perf) data
     - Statistical analysis ready for detailed review

### **Next Steps**
- Detailed insights and analysis to be presented in next meeting
- Performance comparison analysis
- Results visualization and reporting


*Last Updated: July 7, 2025*