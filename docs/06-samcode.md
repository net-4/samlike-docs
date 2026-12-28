---
title: samcode syntax
section: Reference
order: 6
---

# samcode syntax

`samcode` is the assembly language, assembled by `samcode/state.c`. It is a
line-oriented language with a label/size preprocessing pass followed by an
assembly pass.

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

A `name:` at the start of a line records its address in the label table during
preprocessing. Since this happens before code generation, labels can be
referenced before their definition, for example by `call f1` when `f1:` appears
later in the file.

## Instructions

### `mov`

```asm
mov r0, 5
mov r1, r0
mov r2, [var]
mov r3, [var + 2]
mov r4, [%r0]
mov r5, [%r0 + 1 * 8]
```

Immediate values are encoded as 32-bit values. `mov` can copy a register, load
one byte from a label or address, or load through a register. In indexed
addressing forms, `p` and `q` must each fit in one byte.

### `lea`

```asm
lea r6, [%r0]
lea r7, [%r0 - 2]
lea r8, [%r0 + 5]
lea r9, [%r0 + 2 * 8]
```

`lea` copies a register or calculates that register plus or minus an offset.

### Control

```asm
.text:
  call f1
  exit

f1:
  mov r0, 100
  ret
```

`call` accepts a label or an absolute address. It saves the return address and
branches to the target; `ret` restores that address so execution continues
after the call.

```asm
nop
ret
exit
```

`nop` does nothing, `ret` returns from a call, and `exit` stops the CPU.

## Not yet supported

- `add`, `addi`, `addi2`, `sub`, `jumpabs`, `push`, `pop`
- `dw`, `equ`, `.extern` / `porta` / `portb` / `pcall` (see [Roadmap](roadmap))
- Comments, `$`-prefixed labels, string escapes beyond the quote handling
  in `db`

Registers are `r0`–`r9`, `rsp`, `rbp`, `rsi`, `rdi`, `rcx`
(see [Memory and registers](memory-and-registers)).
