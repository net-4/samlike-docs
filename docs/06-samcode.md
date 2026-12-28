---
title: samcode syntax
section: Reference
order: 6
---

# samcode syntax

`samcode` is the assembly language, assembled by `samcode/state.c`. It is a
single-pass, line-oriented language: sections, labels, then instructions.

## Sections

```asm
.data:
  var: db 10, 20
  var2: db "Hello, World!", 0

.text:
  mov r0, 5
  exit
```

`.data:` (checked with the colon) fills memory from address 0. `.text` fills
from address 8192. Everything before a section header, or an unrecognised
instruction, is skipped.

## Data: `db`

`db` writes bytes into `.data`: decimal numbers and string literals
(single or double quotes), comma-separated:

```asm
var: db 10, 20
var2: db "Hello, World!", 0
var3: db 'a', 0
```

There is no `dw` (double word) yet, and no `times` repetition.

## Labels

A `name:` at the start of a line records the current address in the label
table. Labels must be **defined before use**, the assembler is single-pass,
so a forward reference exits with `label '…' not found`.

## Instructions

### `mov`

```asm
mov r0, 5          ; movi: imm32 into register
mov r1, r0         ; reg <- reg
mov r2, [var]      ; load byte at label address
mov r3, [var + 2]  ; load byte at label + p * q  (p = 2, q defaults to 1)
mov r4, [%r0]      ; load byte at address in r0
mov r5, [%r0 + 1 * 8] ; load byte at r0 + 1 * 8
```

`p` and `q` must each fit in one byte; the assembler checks this.

### `lea`

```asm
lea r6, [%r0]        ; r6 = r0
lea r7, [%r0 - 2]    ; r7 = r0 - 2
lea r8, [%r0 + 5]    ; r8 = r0 + 5
lea r9, [%r0 + 2 * 8] ; r9 = r0 + 16
```

### Control

```asm
nop     ; do nothing
ret     ; return from call (pop return address)
exit    ; stop the CPU
```

`call` is a stub at the moment: it is recognised but emits no code.

## Not yet supported

- `add`, `sub`, `call` (real codegen), `jump`, `push`, `pop`
- `dw`, `equ`, `.extern` / `porta` / `portb` / `pcall` (see [Roadmap](roadmap))
- Comments, `$`-prefixed labels, string escapes beyond the quote handling
  in `db`

Registers are `r0`–`r9`, `rsp`, `rbp`, `rsi`, `rdi`, `rcx`
(see [Memory and registers](memory-and-registers)).
