# Qyvenc Compiler Roadmap

`qyvenc` is implemented in Rust. The compiler should start with a strict,
testable frontend and preserve high-level safety and optimization facts into
every backend.

## Milestone 1: Frontend Contract

- Tokenize and parse a small Qyven subset.
- Require `effects(...)` on every function.
- Model scalar types, references, and `heap<T>`.
- Emit deterministic diagnostics with source spans.

## Milestone 2: Safety and Optimization Facts

- Reject effect escalation: pure callers cannot call `io`, `heap`, `mem`, `ffi`,
  or `unsafe` functions.
- Reject implicit heap allocation.
- Reject obvious aliasing for non-aliased reference parameters and local
  reference borrows.
- Reject division and remainder hazards unless the divisor is statically nonzero
  or the enclosing function declares `unsafe`.
- Keep noalias, mutability, heap, and effect facts in typed AST or MIR.

## Milestone 3: Backend

- Emit C as a bootstrap backend with `restrict` on normal reference parameters.
- Add LLVM IR generation once frontend facts are stable.
- Preserve alignment, noalias, readonly, memory effects, and allocation metadata
  in backend IR.

## Milestone 4: Optimization-Domain Features

- Static-size arrays and slices with explicit alias policy.
- Region or arena allocation with effect tracking.
- Vectorization-friendly loop forms.
- Explicit layout, alignment, and target feature declarations.
- Benchmark suite against unannotated C, C++, and Fortran baselines.
