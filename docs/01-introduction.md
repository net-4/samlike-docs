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

| Piece | State |
|---|---|
| Emulator (`cpu.c`, `opcodes.c`, `sammem.c`) | Working, fetch/decode/execute loop, stack, flags |
| Assembler (`samcode/state.c`) | Working for `.data:` / `.text:`, `db`, labels (including forward references), `mov`, `lea`, `call`, `nop`, `ret`, `exit` |
| Host-function ports (`.extern`, `porta`/`portb`/`pcall`) | Designed in the README, **not implemented** |
| `dw`, comments, assembler `add` / `addi` / `addi2` / `sub` / `jumpabs` / `push` / `pop` | **Not implemented yet** |

See [Roadmap](roadmap) for what is planned and [Known issues](roadmap#known-issues) for what is known to be wrong.

## How the pieces fit

1. You write a `samcode` program (`.asm`).
2. `sc_preprocess()` first records label addresses, including labels defined
   later in the file. `sc_init()` then parses the source line by line and writes
   bytes directly into emulator memory: data into `.data`, instructions into
   `.text`.
3. `sam_cpu_emulate()` runs the program from `.text` until `exit` (or an
   unknown/stop signal).

The whole library builds as one static library, `libsamlike.a`, from
`CMakeLists.txt`.
