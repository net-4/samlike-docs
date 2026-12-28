---
title: Opcode reference
section: Reference
order: 5
---

# Opcode reference

Defined in `opcodes.h` / `opcodes.c`. Every encoder returns a pointer to one
shared 31-byte instruction buffer (`__sam_inst_buf`); copy it into memory with
`sam_cpu_append_insts()`.

| Value | Name | Encoding | Bytes | Assembler |
|---:|---|---|---:|---|
| 1 | `MOVI` | `mov reg, imm32` | 6 | `mov rX, <num>` |
| 2 | `MOV_R_R` | `mov reg1, reg2` | 3 | `mov rX, rY` |
| 3 | `MOV_R_MA` | `mov reg, [2-byte address]` | 4 | `mov rX, [label]` / `[addr]` |
| 4 | `MOV_R_MA_AM` | `mov reg, [addr + p(1) * q(1)]` | 6 | `mov rX, [label + p * q]` |
| 5 | `MOV_R_RMA` | `mov reg, [%reg]` | 3 | `mov rX, [%rY]` |
| 6 | `MOV_R_RMA_AM` | `mov reg, [%reg + p * q]` | 5 | `mov rX, [%rY + p * q]` |
| 7 | `LEA_R` | `lea reg1, [reg2]` | 3 | `lea rX, [%rY]` |
| 8 | `LEA_RPMA_AM` | `lea reg1, [reg2 + p * q]` | 5 | `lea rX, [%rY + p * q]` |
| 9 | `LEA_RMMA_AM` | `lea reg1, [reg2 - p * q]` | 5 | `lea rX, [%rY - p * q]` |
| 10 | `CALL` | `call 2-byte location` | 3 | `call label` / `call <address>` |
| 11 | `RET` | `ret` | 1 | `ret` |
| 12 | `NOP` | `nop` | 1 | `nop` |
| 13 | `PUSH_R` | push register (1 byte) | n/a | no |
| 14 | `PUSHI` | push immediate (1 byte) | n/a | no |
| 15 | `POP` | pop 1 byte into `r0` | n/a | no |
| 16 | `JUMP_ABS` | 2-byte jump address | 3 | no |
| 17 | `ADD_R_R` | `add reg1, reg2` | 3 | no |
| 18 | `ADDI` | `add reg, imm8` | 3 | no |
| 19 | `ADDI2` | `add reg, imm32` | 6 | no |
| 20 | `SUB_R_R` | `sub reg1, reg2` | 3 | no |
| 21 | `EXIT` | `exit` | 1 | `exit` |

## Notes

- **Assembler coverage is incomplete.** The assembler can emit `mov`, `lea`,
  `call`, `nop`, `ret` and `exit`. The CPU also has `jumpabs`, `add`, `addi`,
  `addi2`, `sub`, `push` and `pop`, but the assembler cannot produce those yet.
  They can be emitted from C with `sam_opc_*()` where an encoder is implemented.
- `PUSH_R` / `PUSHI` / `POP` encoders are stubs: they return the shared buffer
  without setting an opcode or length.
- `call` accepts an absolute address or a label. The prepass records labels
  before code generation, so a call can target a label later in the source.
  Execution pushes a return address; `ret` restores it.
- `[addr]` loads read a **single byte** from memory into the register
  (zero-extended), not a word.
- `lea` with a plain register copies the register value; the `± p * q` forms
  compute `reg + p*q` or `reg - p*q` (`p` and `q` are 1-byte, assembler-checked).
- `add`/`sub` set `CF`/`ZF` (never clear them); `movi` decodes its 4-byte
  immediate big-endian.
