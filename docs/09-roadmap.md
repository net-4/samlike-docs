---
title: Roadmap and known issues
section: Meta
order: 9
---

# Roadmap and known issues

## Planned

From the README design and the shape of the code:

- **Host-function linkage**: `.extern name` / `.extern[alias] name`, with
  `porta` (lookup-table address), `portb` (function code in the table) and
  `pcall` to invoke a C function from the backend. This is the core of the
  `net4::browser` scripting use case.
- **More assembler codegen**: `add`, `addi`, `addi2`, `sub`, `jumpabs`,
  `push` and `pop`.
- **Data directives**: `dw` (4-byte values) and string `times` repetition.
- **Conditional branches** consuming `CF`/`ZF`.

## Known issues

- **Flags are never cleared.** `CF` and `ZF` are set to `1` on overflow / zero
  results but never reset to `0`.
- **Limited assembler prepass.** Forward label references now work, but the
  label/size prepass must stay in sync with supported code generation. There is
  no comment handling (`;` is not stripped), and `dw`/`equ` do not exist.
- **Stub encoders.** `sam_opc_pushr()`, `sam_opc_pushi()` and `sam_opc_pop()`
  return the shared buffer without setting opcode or length.
- **`lea rX, [reg]` copies the register**, it does not compute an address
  from memory, by design at the moment, but easy to misread.
- **`[addr]` loads one byte**, not a word, loads are zero-extended bytes.
- **Global CPU state.** `sam_cpu_emulate()` stores the CPU in a file-static
  `_cpu`; the emulator is not re-entrant or thread-safe.
- **No tests with assertions.** `tests/test.c` prints state for manual
  inspection; the current `tests/code.asm` is a forward-call/return smoke test.
  `test1()` is dead code (`if (0)` / `if (1)` branches).
- **Register renumbering break.** `r8`/`r9` were added and `rsp`–`rcx`
  renumbered (11–15), so previously assembled byte code is stale.

## Status at a glance

`samlike` is an actively developed toy / research CPU (all history is from
December 2026). The emulator and a subset of the assembler work end to end;
the host-function port system that motivates the project is still a design.
