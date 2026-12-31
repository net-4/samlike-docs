---
title: Examples
section: Examples
order: 8
---

# Examples

## `tests/code.asm`: Fibonacci

The bundled test program computes `fib(10)`, with `fib(0) = 0`:

```asm
.text:
  ; a simple program to calculate fib (n) with fib (0) = 0
  mov r0, 0; variable 1
  mov r1, 1; variable 2
  mov r2, 10; n

l1:
  cmp r2, 0; while (r2 != 0)
  jz l1_end
  sub r2, 1; r2 = r2 - 1
  mov r3, r0; r3 = r0
  mov r0, r1; r0 = r1
  add r1, r3; r1 = r1 + r3
  jmp l1

l1_end:
  exit
```

`tests/fib.asm` is the same program. It keeps two neighbouring Fibonacci numbers in `r0` and `r1`, and counts `r2`
down to 0. It ends with `r0 = 55` (`fib(10)`) and `r1 = 89` (`fib(11)`).

## Recursion with the stack

This subroutine adds `r1 + (r1 - 1) + … + 1` into `r0` by calling itself:

```asm
.text:
  mov r1, 5
  call sum
  exit

; r0 = r0 + r1 + (r1 - 1) + ... + 1
sum:
  cmp r1, 0
  jz done
  add r0, r1
  push2 r1          ; save r1 across the recursive call
  sub r1, 1
  call sum
  pop2 r1
done:
  ret
```

It ends with `r0 = 15`, `r1` back at `5`, and `rsp` back at `32767`.

## Addressing modes: `mov` and `lea`

`tests/mov_lea.asm` demonstrates the memory and address-calculation forms:

```asm
.data:
  var: db 10, 20
  var2: db "Hello, World!", 0

.text:
  mov r0, 5
  mov r1, r0
  mov r2, [var]
  mov r3, [var + 2]
  mov r4, [%r0]
  mov r5, [%r0 + 1 * 8]

  lea r6, [%r0]
  lea r7, [%r0 - 2]
  lea r8, [%r0 + 5]
  lea r9, [%r0 + 2 * 8]

  exit
```

It demonstrates, in order:

| Instruction | Effect |
|---|---|
| `mov r0, 5` | `r0 = 5` (`movi`) |
| `mov r1, r0` | `r1 = 5` |
| `mov r2, [var]` | `r2 = mem[0] = 10` |
| `mov r3, [var + 2]` | `r3 = mem[2] = 'H'` (72), the first byte of the string |
| `mov r4, [%r0]` | `r4 = mem[5] = 'l'` (108), address taken from `r0` |
| `mov r5, [%r0 + 1 * 8]` | `r5 = mem[13] = 'd'` (100) |
| `lea r6, [%r0]` | `r6 = r0 = 5` |
| `lea r7, [%r0 - 2]` | `r7 = 3` |
| `lea r8, [%r0 + 5]` | `r8 = 10` |
| `lea r9, [%r0 + 2 * 8]` | `r9 = 21` |

## Test programs

Run any of these with `SAMLIKE_TEST_EXE`. Nothing checks the results, so compare
the registers yourself:

| File | Exercises | Expected result |
|---|---|---|
| `tests/add.asm` | `add`, `add2` | `r0 = 1005` |
| `tests/call_ret.asm` | `call`, `ret` | `r0 = 100` |
| `tests/code.asm`, `tests/fib.asm` | loop, `cmp`, `jz`, `jmp` | `r0 = 55`, `r1 = 89` |
| `tests/loop_jnz.asm` | `jnz` countdown | `r0 = 1` |
| `tests/mov_lea.asm` | addressing modes | see the table above |
| `tests/push_pop.asm` | `push`, `push2`, `pop`, `pop2` | `r2 = 10`, `r3 = 20`, `r6 = 2147483600` |
| `tests/jmp.asm` | `jmp` | never ends |

`tests/jmp.asm` jumps back to its start forever, so stop it with Ctrl+C.

## The README's vision example

The top-level README shows a longer, aspirational host-linkage program using
`.extern`, `dw`, `rep movsb` and `$`-prefixed labels to call functions such as
`get_element_by_id` and `add_event_listener` from `net4::browser`. Internal
`call label` works, and `$` is allowed in label names, but external-function
linkage and the other listed features are not implemented. Treat that example
as a design target, not runnable code. It is what the [Roadmap](roadmap) is
about.
