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

`.data:` fills memory from address 0. `.text:` fills from address 8192. Write
both with the colon, on a line of their own.

## Comments

`;` starts a comment that runs to the end of the line. A `;` inside a quoted
`db` string is ordinary data.

```asm
; a comment on its own line
.data:
  s: db "a;b", 0     ; this semicolon-in-quotes string is 4 bytes

.text:
  mov r0, [s + 1]    ; r0 = 59, the ';' character
  exit
```

## Labels

A `name:` records an address in the label table. Names use letters, digits,
`_` and `$`, up to 31 characters. Labels are collected before code generation,
so `jmp`, `jz`, `jnz`, `call` and `[label]` can refer to a label defined later.

A label can stand on its own line or in front of an instruction, with or
without a comment:

```asm
.text:
  mov r0, 3
loop:                ; repeat until r0 is 0
  sub r0, 1
  cmp r0, 0
  jnz loop
end: exit
```

## Data: `db`

`db` writes bytes into `.data`: decimal numbers and string literals
(single or double quotes), comma-separated:

```asm
var: db 10, 20
var2: db "Hello, World!", 0
var3: db 'a', 0
```

Three limits to watch:

- Only numbers and strings are understood. Anything else, such as `db -1` or
  `db 1, x`, makes the assembler **hang**.
- A number above 255 keeps only its low 8 bits: `db 300` stores 44.
- Keep each `db` line to 255 bytes. A longer line puts the labels after it at
  the wrong address, so split it.

There is no `dw` (double word) yet, and no `times` repetition.

## Moving data: `mov`

```asm
mov r0, 5
mov r1, r0
mov r2, [var]
mov r3, [var + 2]
mov r4, [%r0]
mov r5, [%r0 + 1 * 8]
```

Immediate values are 32 bits. `mov` can copy a register, load one byte from a
label or address, or load through a register. In indexed addressing forms, `p`
and `q` must each fit in one byte. There is no instruction that stores a
register to memory, apart from the stack instructions.

The offset in brackets can only be added: `mov` ignores `- n`.

## Addresses: `lea`

```asm
lea r6, [%r0]
lea r7, [%r0 - 2]
lea r8, [%r0 + 5]
lea r9, [%r0 + 2 * 8]
```

`lea` copies a register or calculates that register plus or minus an offset. It
takes registers only, not labels.

## Arithmetic: `add` and `sub`

```asm
add r0, r1          ; r0 = r0 + r1
add r0, 5           ; number from 0 to 255
add2 r0, 100000     ; 32-bit number
sub r0, r1          ; r0 = r0 - r1
sub r0, 5
sub2 r0, 100000
```

Results wrap around at 32 bits, so `0 - 1` gives `4294967295`.

- `add` and `sub` keep only the **low 8 bits** of a number, without a warning:
  `add r0, 300` adds 44. Use `add2` or `sub2` for anything above 255.
- `add2` and `sub2` take a **number only**. With a register as the second
  operand the assembler stops with `invalid use of add2` (or `sub2`).

## Comparing and jumping

```asm
cmp r0, r1
cmp r0, 10          ; number from 0 to 255
jz equal            ; jump if the zero flag is set
jnz different       ; jump if the zero flag is clear
jmp done            ; always jump
```

`cmp` subtracts without keeping the result and sets the
[flags](memory-and-registers#flags). `jz` and `jnz` read the zero flag. The
target is a label or a decimal address. There are no "less than" or "greater
than" jumps yet.

Like `add`, `cmp` keeps only the low 8 bits of a number. To compare with a
larger value, load it into a register first.

### Always `cmp` before `jz` / `jnz`

`add` and `sub` set the zero flag when the result is 0, but never clear it. A
flag set earlier stays set:

```asm
.text:
  cmp r0, 0         ; r0 is 0, so this sets the zero flag
  mov r2, 3
loop:
  add r0, 1
  sub r2, 1         ; does not clear the flag
  jnz loop          ; falls through at once: r0 ends at 1, not 3
  exit
```

Adding `cmp r2, 0` just before `jnz loop` fixes it.

## Stack: `push` and `pop`

```asm
push r0             ; 1 byte: the low byte of r0
push 255            ; 1 byte: a number from 0 to 255
push2 r0            ; 4 bytes: the whole register
pop r1              ; 1 byte, zero-extended into r1
pop2 r1             ; 4 bytes
```

The `2` suffix means "the full 32-bit value", not 2 bytes. `push2` takes a
register only. Pop with the same width that you pushed.

## Subroutines and stopping

```asm
.text:
  call f1
  exit

f1:
  mov r0, 100
  ret
```

`call` accepts a label or an absolute address. It saves the return address on
the stack and branches; `ret` restores it. `nop` does nothing and `exit` stops
the CPU. Every path through a program has to reach `exit`: running past the
last instruction crashes the emulator.

## What happens to mistakes

The assembler rejects only some bad input. Much of it is skipped silently, so
check these first when a program misbehaves.

| Input | Result |
|---|---|
| Unknown mnemonic, such as `inc r0`, `jne loop` or `MOV r0, 1` | Line is skipped, no message |
| `addi`, `subi` or `movi` | The assembler aborts on a failed assertion |
| `lea r0, [var]` or `lea r0, var` | The assembler aborts on a failed assertion |
| `mov r0, [%r1 - 2]` | `- 2` is ignored: loads from `r1` |
| `mov r0, [nope]` or `mov r0, [r1]` (no `%`) | `label 'nope' not found`, exit status 11 |
| `add2 r0, r1` or `sub2 r0, r1` | `invalid use of add2` / `sub2`, exit status 1 |
| `db -1`, or `db` with a name | The assembler hangs |
| `dw 10` | Line is skipped, no message |
| `mov rax, 5` (no such register) | The assembler aborts on a failed assertion |
| `add rax, 5` | No error: writes to a register that does not exist |
| `r10` and above | Only the first digit is read: `r10` means `r1` |
| `mov r0`, `add r0` or `cmp r0` with no second value | No error |
| `mov r0, -1`, or `mov r0, x` without brackets | Line is skipped, no message |
| `add r0, -1` or `add r0, foo` | Assembles as `add r0, 0` |
| `cmp r0, -1` | `invalid number, err: 2` |
| `mov r0, 0x10` (no hex) | `error parsing number: 2` |
| Undefined label in `jmp` / `jz` / `jnz` / `call` | `label err: 11`, exit status 11 |
| `push 256` | `number 256 out of bounds` |
| `push2 5` | `push2 expects register` |

Mnemonics are matched by their first letters, so a misspelling such as `return`
assembles as `ret`.

## Not yet supported

- `dw`, `equ`, `times`
- `.extern` / `porta` / `portb` / `pcall` (see [Roadmap](roadmap))
- Hexadecimal and negative numbers, string escapes in `db`
- Jumps on flags other than the zero flag

Registers are `r0`–`r9`, `rsp`, `rbp`, `rsi`, `rdi`, `rcx`
(see [Memory and registers](memory-and-registers)).
