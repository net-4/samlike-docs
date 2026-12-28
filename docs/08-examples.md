---
title: Examples
section: Examples
order: 8
---

# Examples

## `tests/code.asm`: the canonical program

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

What it demonstrates, in order:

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

Running it with `SAMLIKE_TEST_EXE` ends with `rsp` untouched at `32767`,
`r8`/`r9` are real registers now, not aliases for `rsp`/`rbp`.

## The README's vision example

The top-level README shows a longer, aspirational program using `.extern`,
`dw`, `movi`, `rep movsb` and `$`-prefixed labels to call host functions
(`get_element_by_id`, `add_event_listener`, `print_string`) from `net4::browser`.
None of those features exist in the assembler yet, treat that example as a
design target, not runnable code. It is what the [Roadmap](roadmap) is about.
