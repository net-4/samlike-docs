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

Addresses are not bounds-checked. A load past `32767`, or a `pop` on an empty
stack, reads outside the array.

## Stack

`sam_cpu_emulate()` sets `rsp` to the stack top before running. `rsp` points at
the next free byte: a push writes there and then moves `rsp` down.

| Instruction | Bytes moved |
|---|---:|
| `push` / `pop` | 1 |
| `push2` / `pop2` | 4 |
| `call` / `ret` | 4 (the return address) |

A 4-byte push writes the most significant byte first, at the highest address.
So after `push2 r0`, the byte at `rsp + 1` is the **low** byte of `r0`.

## Registers

Registers are **1-based** codes, stored in `reg_t.v[REG_COUNT]` and accessed
through `REG(X)`, which indexes `v[X - 1]`. All are 32 bits:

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

Six flags, stored in `flags_t`. `cmp` computes all of them from `a - b`,
setting or clearing each one:

| Flag | After `cmp` it is 1 when | Also set by |
|---|---|---|
| `CF` (carry) | `a < b` (unsigned) | `add` on overflow, `sub` on borrow |
| `ZF` (zero) | `a == b` | `add` / `sub` when the result is 0 |
| `SF` (sign) | bit 31 of the result is 1 | |
| `OF` (overflow) | the signed subtraction overflows | |
| `PF` (parity) | the low byte of the result has an even number of 1 bits | |
| `AF` (auxiliary) | there is a borrow out of bit 3 | |

Only `ZF` is read by any instruction (`jz` and `jnz`). The others can be read
from C through `cpu.flag.v[RF_CF]` and so on.

The `add` and `sub` families only ever **set** `CF` and `ZF`. They never clear
them, so use `cmp` before a conditional jump.
`mov`, `lea` and the stack instructions leave the flags alone.
