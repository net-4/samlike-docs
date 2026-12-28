---
title: Examples
section: Examples
order: 8
---

# Examples

## `tests/code.asm`: forward call and return

```asm
.text:
  call f1
  exit

f1:
  mov r0, 100
  ret
```

`f1` is defined after its call. The prepass records it at address `8196`
(`.text` begins at `8192`; `call` uses three bytes and `exit` one). The CPU
calls `f1`, sets `r0` to `100`, returns to `exit`, and stops. The smoke test
leaves `r0` at `100` and restores the stack pointer.

## Addressing modes: `mov` and `lea`

This separate sample demonstrates the memory and address-calculation forms:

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

Save this sample as a separate `.asm` file and pass it to `SAMLIKE_TEST_EXE`.
It ends with `rsp` untouched at `32767`; `r8`/`r9` are real registers now, not
aliases for `rsp`/`rbp`.

## The README's vision example

The top-level README shows a longer, aspirational host-linkage program using
`.extern`, `dw`, `rep movsb` and `$`-prefixed labels to call functions such as
`get_element_by_id` and `add_event_listener` from `net4::browser`. Internal
`call label` works, but external-function linkage and the other listed
features are not implemented. Treat that example as a design target, not
runnable code. It is what the [Roadmap](roadmap) is about.
