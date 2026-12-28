---
title: Memory and registers
section: Concepts
order: 4
---

# Memory and registers

## Memory map

One flat, zero-initialised array of **32,768 bytes** (`SAMMEM_MEMORY_SIZE`),
declared in `sammem.h`:

| Region | Address | Notes |
|---|---|---|
| `.data` | `0` | Labels resolve relative to this base |
| `.text` | `8192` | Instruction pointer starts at `8191`, first fetch is `8192` |
| Stack top | `32767` | Stack grows **down** from here |

`sam_cpu_emulate()` initialises `rsp` to the stack top before running.
`call` pushes the return address (4 bytes) onto the stack; `ret` pops it.
`push`/`pop` are 1-byte operations (see the [opcode table](opcodes)).

## Registers

Registers are **1-based** codes, stored in `reg_t.v[REG_COUNT]` and accessed
through `REG(X)`, which indexes `v[X - 1]`:

| Register | Code | Register | Code |
|---|---|---|---|
| `r0` | 1 | `r6` | 7 |
| `r1` | 2 | `r7` | 8 |
| `r2` | 3 | `r8` | 9 |
| `r3` | 4 | `r9` | 10 |
| `r4` | 5 | `rsp` | 11 |
| `r5` | 6 | `rbp` | 12 |
| `rsi` | 13 | `rdi` | 14 |
| `rcx` | 15 | | |

The assembler resolves names in `_resolve_register()`: `r0`–`r9` by digit, and
`rsp`, `rbp`, `rsi`, `rdi`, `rcx` by suffix. `REG_COUNT` is 16.

> A note on history: `r8`/`r9` briefly did not exist and `r8`/`r9` text
> resolved onto `rsp`/`rbp`. They were then added as real registers
> (`REG_R8`/`REG_R9`) and the named registers renumbered, so any byte code
> assembled before that change using `rsp`–`rcx` is stale.

## Flags

Two flags, stored in `flags_t`:

| Flag | Set when |
|---|---|
| `CF` (carry) | An `add`/`addi`/`addi2` overflows, or a `sub` borrows (`uu < vv`) |
| `ZF` (zero) | An `add`/`sub` family result is `0` |

Flags are only ever set to `1`, never cleared, see [Known issues](roadmap#known-issues).
There are no conditional branches that consume them yet.
