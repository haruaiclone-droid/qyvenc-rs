# Qyven Language Design

Qyven optimizes for safety and maximum generated-code speed. Usability,
compilation speed, implicit convenience, and compatibility with popular language
habits are secondary.

## Core Principles

### Explicit Effects

Every function declares an effect set. `pure` means no observable side effects
and no heap allocation. Other effects are opt-in capabilities:

- `io`: the function may perform observable I/O.
- `heap`: the function may allocate or release heap memory.
- `mem`: the function may mutate through a reference or heap pointer.
- `ffi`: the function may cross the Qyven ABI boundary.
- `unsafe`: the function may use unchecked operations.

The compiler rejects calls when the callee's effects are not a subset of the
caller effects. This keeps local reasoning cheap and makes optimizer assumptions
auditable.

Local mutation is not automatically a `mem` effect. A function may update stack
locals while remaining `pure`; `mem` is reserved for mutation that can be
observed through aliases, references, heap-owned values, or foreign code.

### Noalias by Default

References are exclusive optimization facts unless a declaration explicitly says
otherwise. A normal reference parameter must be lowered as non-aliasing metadata
where the backend supports it.

Aliasing is a capability, not the default. Code that asks for aliasing loses the
optimization fact locally and must be easy to find in review.

### Heap Is Visible

Heap allocation must appear in both the expression and the enclosing effect set.
Values that live on the heap use heap-visible types such as `heap<T>`.

This rule gives the compiler and code reviewer a direct answer to the question:
"Can this code allocate?"

### Ownership Is an Optimization Interface

Ownership, borrowing, alignment, and lifetime facts are not just safety tools.
They are part of the optimizer contract. Qyven code should preserve those facts
through the middle-end and backend instead of rediscovering them from low-level
IR.

## Initial Syntax Sketch

```qyv
fn add(x: i32, y: i32) -> i32 effects(pure) {
    return x + y;
}

fn bump(ptr: &mut i32) -> void effects(mem) {
    *ptr = *ptr + 1;
}

fn make_value(seed: i32) -> heap<i32> effects(heap) {
    return heap(seed);
}
```

## Unsafe Arithmetic Boundaries

Qyven safe code should not inherit C and LLVM undefined behavior by accident.
Division and remainder by a literal zero are rejected. Division or remainder by
a dynamic value requires `effects(unsafe)` unless the compiler can prove the
divisor is nonzero.

This rule is intentionally strict: it keeps the safe subset auditable while
still allowing optimization-focused code to opt into unchecked arithmetic when
the programmer has external proof.

## Performance Contract

The compiler should treat safe defaults as optimization guarantees:

- Non-aliasing references become `noalias` or `restrict`.
- Pure functions can be reordered, commoned, or removed when their result is
  unused.
- Pure functions that do not touch external memory can lower to LLVM
  `memory(none)`; read-only reference functions can lower to `memory(read)`.
- Heap-free functions can be analyzed without hidden allocation edges.
- Effect boundaries make calls easier to classify for inlining and scheduling.

The language should reject programs that would force the optimizer to guess about
these properties unless the programmer explicitly opts into the weaker behavior.
