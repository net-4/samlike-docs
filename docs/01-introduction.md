---
title: Introduction
section: Getting Started
order: 1
---

# Introduction

`samlike` is a **simple emulator with an assembler**. It pairs a small custom
CPU with a custom assembly language called `samcode`, implemented in C.

The project started as `asmlike`, then `sam`, and landed on `samlike`. It was
made to solve the *scripting problem* in `net4::browser`: instead of embedding
a JavaScript interpreter, the browser can expose C functions to `samcode`
programs and let them call back into the host, much like microcontroller
assemblers use hardware ports.

## What exists today

| Piece | State |
|---|---|
| Emulator (`cpu.c`, `opcodes.c`, `sammem.c`) | Working, fetch/decode/execute loop, stack, flags |
| Assembler (`samcode/state.c`) | Working for `.data:` / `.text:`, `db`, labels, `mov`, `lea`, `nop`, `ret`, `exit` |
| Host-function ports (`.extern`, `porta`/`portb`/`pcall`) | Designed in the README, **not implemented** |
| `dw`, comments, assembler `add` / `call` / `push` | **Not implemented yet** |

See [Roadmap](roadmap) for what is planned and [Known issues](roadmap#known-issues) for what is known to be wrong.

## How the pieces fit

1. You write a `samcode` program (`.asm`).
2. The assembler parses it line by line and writes bytes directly into the
   emulator's memory: data into `.data`, instructions into `.text`.
3. `sam_cpu_emulate()` runs the program from `.text` until `exit` (or an
   unknown/stop signal).

The whole library builds as one static library, `libsamlike.a`, from
`CMakeLists.txt`.
