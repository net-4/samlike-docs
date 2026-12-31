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
- **Data directives**: `dw` (4-byte values) and string `times` repetition.
- **More conditional jumps**: `cmp` already computes all six flags, but only
  `jz` and `jnz` read one.

## Known issues

### Assembler

- **`db` can hang.** The size pass only handles digits and quotes, so `db -1` or
  `db 1, x` loops forever.
- **Long `db` lines move labels.** The size of a line is kept in one byte, so
  past 255 bytes the labels after it point to the wrong address.
- **Numbers are cut to 8 bits** by `db`, `add`, `sub` and `cmp` without a
  warning: `add r0, 300` adds 44.
- **Register names are barely checked.** `r10` is read as `r1`, and
  `add rax, 5` is accepted.
- **Mistakes are skipped silently**: unknown mnemonics, negative numbers in
  `mov`, bad operands in `add` / `sub`, and `- n` offsets in `mov`. See
  [What happens to mistakes](samcode#what-happens-to-mistakes).
- **Some input aborts the assembler** on a failed assertion instead of giving an
  error: `addi`, `subi`, `movi`, `lea` with a label, and `mov` to an unknown
  register.

### CPU

- **No `exit`, no stop.** Running past the last instruction crashes.
- **`add` and `sub` never clear flags.** `CF` and `ZF` stay set until the next
  `cmp`.
- **No bounds checks** on memory loads or the stack.
- **`[addr]` loads one byte**, not a word, loads are zero-extended bytes.
- **`lea rX, [reg]` copies the register**, it does not compute an address
  from memory, by design at the moment, but easy to misread.

### Project

- **Global state.** The CPU and the assembler each keep a file-static pointer,
  so neither is re-entrant or thread-safe.
- **No tests with assertions.** `tests/` has small programs for each feature,
  but `tests/test.c` only prints state for manual inspection, and `ctest`
  crashes because it passes no file. `test1()` is not called from `main`.
- **Old byte code is stale.** Opcodes (and earlier, register codes) have been
  renumbered, so reassemble from source.

## Status at a glance

`samlike` is an actively developed toy / research CPU (its history starts in
late December 2026). The emulator and assembler work end to end, including
loops and recursion; the host-function port system that motivates the project
is still a design.
