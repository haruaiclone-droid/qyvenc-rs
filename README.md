# Qyven / Qyvenc

Qyven is an experimental systems language for code that values safety and peak
runtime performance above ergonomics, compilation speed, and broad appeal.

`qyvenc` is the Rust implementation of the Qyven compiler.

## Design Direction

Qyven is intentionally close to Rust where Rust already maps safety to static
reasoning, but it is stricter in places where common language convenience hides
performance costs from the optimizer.

- Effects are explicit and checked. A function must declare whether it may do
  I/O, allocate heap memory, mutate through references or heap pointers, call
  foreign code, or perform unchecked operations.
- Aliasing is forbidden by default for references. The compiler should be able
  to lower normal references to backend `noalias` or `restrict` information.
- Heap use is visible in types and effects. Stack and region-style ownership are
  preferred; heap allocation must be requested explicitly.
- Unsafe capability is narrow and lexical. Any escape hatch must be marked in
  the surrounding effect set and should not infect code that does not need it.
- Optimization metadata is part of the language contract, not a late backend
  guess. The compiler should preserve ownership, noalias, alignment, and effect
  information into LLVM or any other backend.

The long-term goal is to make straightforward Qyven code beat straightforward
C, C++, and Fortran in optimization-heavy domains by giving the compiler more
facts than those languages normally expose.

## Compiler Roadmap

The first useful `qyvenc` milestone should include:

1. A parser and diagnostic pipeline for a small, stable Qyven subset.
2. A semantic checker for explicit effects, noalias references, heap allocation,
   and unsafe arithmetic boundaries.
3. A simple backend that can emit C or LLVM IR while preserving noalias and
   explicit allocation information.
4. Tests that lock down safety failures before optimizer work begins.

LLVM is an acceptable production backend, but early milestones can use a C
backend to validate the language contract quickly.
