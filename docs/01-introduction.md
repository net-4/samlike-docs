---
title: Introduction
section: Getting Started
order: 1
---

# Introduction

`samlike` is a **simple emulator with an assembler**. It pairs a small custom
CPU with a custom assembly language called `samcode`, implemented in C.

The project started as `asmlike`, then `sam`, and landed on `samlike`. It aims
to solve the *scripting problem* in `net4::browser` without embedding a
JavaScript interpreter. The planned integration would expose C functions to
`samcode`, much like microcontroller assemblers use hardware ports, but host
function linkage is not implemented yet.

## What exists today

`samcode` can now express loops, conditions, subroutines and recursion. The
bundled test program, `tests/code.asm`, computes a Fibonacci number.

| Piece | State |
|---|---|
| Emulator (`cpu.c`, `opcodes.c`, `sammem.c`) | Working: 29 opcodes for moves, `lea`, add and subtract, compare, jumps, call/return and the stack |
| Assembler (`samcode/state.c`) | Working: `.data:` / `.text:`, `db`, `;` comments, labels with forward references, and every opcode |
| Host-function ports (`.extern`, `porta`/`portb`/`pcall`) | Designed in the README, **not implemented** |
| `dw`, `equ`, `times` | **Not implemented yet** |

The assembler still accepts some bad input without complaint, so read
[What happens to mistakes](samcode#what-happens-to-mistakes) before writing
larger programs. Bugs are listed under [Known issues](roadmap#known-issues).

## How the pieces fit

1. You write a `samcode` program (`.asm`).
2. `sc_preprocess()` first records label addresses, including labels defined
   later in the file. `sc_init()` then parses the source line by line and writes
   bytes directly into emulator memory: data into `.data`, instructions into
   `.text`.
3. `sam_cpu_emulate()` runs the program from `.text` until it reaches `exit`.

The whole library builds as one static library, `libsamlike.a`, from
`CMakeLists.txt`.
