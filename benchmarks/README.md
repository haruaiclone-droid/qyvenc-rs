# Qyvenc Benchmarks

This directory contains small benchmark kernels used to keep Qyven's performance
goal concrete.

The first harness compares:

- Qyven source compiled through `qyvenc emit-llvm` and `clang -O2`
- equivalent C compiled with `clang -O0`
- equivalent C compiled with `clang -O2`

The immediate goal is not to claim a stable win. It is to keep a reproducible
path for checking whether Qyven's explicit effects, noalias references, and heap
visibility are reaching a backend that can optimize them.

## Running

From the repository root:

```powershell
.\benchmarks\run.ps1 -Runs 7
```

Generated files are written under `target/benchmarks`.
