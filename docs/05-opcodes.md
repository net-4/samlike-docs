---
title: Opcode reference
section: Reference
order: 5
---

# Opcode reference

Defined in `opcodes.h` / `opcodes.c`. Every encoder returns a pointer to one
shared 31-byte instruction buffer (`__sam_inst_buf`); copy it into memory with
`sam_cpu_append_insts()`.

There are 29 opcodes, and `samcode` has a way to write every one of them.

## Data movement

| Value | Name | Operation | Bytes | Assembler |
|---:|---|---|---:|---|
| 1 | `MOVI` | `reg = imm32` | 6 | `mov rX, <num>` |
| 2 | `MOV_R_R` | `reg1 = reg2` | 3 | `mov rX, rY` |
| 3 | `MOV_R_MA` | `reg = mem[addr]` | 4 | `mov rX, [label]` / `[addr]` |
| 4 | `MOV_R_MA_AM` | `reg = mem[addr + p * q]` | 6 | `mov rX, [label + p * q]` |
| 5 | `MOV_R_RMA` | `reg1 = mem[reg2]` | 3 | `mov rX, [%rY]` |
| 6 | `MOV_R_RMA_AM` | `reg1 = mem[reg2 + p * q]` | 5 | `mov rX, [%rY + p * q]` |
| 7 | `LEA_R` | `reg1 = reg2` | 3 | `lea rX, [%rY]` |
| 8 | `LEA_RPMA_AM` | `reg1 = reg2 + p * q` | 5 | `lea rX, [%rY + p * q]` |
| 9 | `LEA_RMMA_AM` | `reg1 = reg2 - p * q` | 5 | `lea rX, [%rY - p * q]` |

## Control flow

| Value | Name | Operation | Bytes | Assembler |
|---:|---|---|---:|---|
| 10 | `CALL` | push return address, jump | 3 | `call label` / `call <addr>` |
| 11 | `RET` | pop return address, jump | 1 | `ret` |
| 12 | `NOP` | nothing | 1 | `nop` |
| 18 | `JUMP_ABS` | jump | 3 | `jmp label` / `jmp <addr>` |
| 25 | `EXIT` | stop the CPU | 1 | `exit` |
| 28 | `JNZ` | jump if `ZF = 0` | 3 | `jnz label` / `jnz <addr>` |
| 29 | `JZ` | jump if `ZF = 1` | 3 | `jz label` / `jz <addr>` |

## Stack

| Value | Name | Operation | Bytes | Assembler |
|---:|---|---|---:|---|
| 13 | `PUSH_R` | push the register's low byte | 2 | `push rX` |
| 14 | `PUSH_R2` | push all 4 bytes of the register | 2 | `push2 rX` |
| 15 | `PUSHI` | push a 1-byte number | 2 | `push <num>` |
| 16 | `POP_R` | pop 1 byte into the register | 2 | `pop rX` |
| 17 | `POP_R2` | pop 4 bytes into the register | 2 | `pop2 rX` |

## Arithmetic and compare

| Value | Name | Operation | Bytes | Assembler |
|---:|---|---|---:|---|
| 19 | `ADD_R_R` | `reg1 += reg2` | 3 | `add rX, rY` |
| 20 | `ADDI` | `reg += imm8` | 3 | `add rX, <num>` |
| 21 | `ADDI2` | `reg += imm32` | 6 | `add2 rX, <num>` |
| 22 | `SUB_R_R` | `reg1 -= reg2` | 3 | `sub rX, rY` |
| 23 | `SUBI` | `reg -= imm8` | 3 | `sub rX, <num>` |
| 24 | `SUBI2` | `reg -= imm32` | 6 | `sub2 rX, <num>` |
| 26 | `CMP_R_R` | set flags from `reg1 - reg2` | 3 | `cmp rX, rY` |
| 27 | `CMP_RI` | set flags from `reg - imm8` | 3 | `cmp rX, <num>` |

## Encoding

An instruction is the opcode byte followed by its operands in order. A register
is one byte holding its [register code](memory-and-registers#registers).
2-byte addresses and 4-byte numbers are stored big-endian. These are bytes
from the assembled `tests/code.asm`:

| Source | Bytes | Meaning |
|---|---|---|
| `mov r2, 10` | `1 3 0 0 0 10` | `MOVI`, register code 3, 4-byte value |
| `cmp r2, 0` | `27 3 0` | `CMP_RI`, register code 3, value 0 |
| `jz l1_end` | `29 32 39` | `JZ`, address 32 × 256 + 39 = 8231 |
| `sub r2, 1` | `23 3 1` | `SUBI`, register code 3, value 1 |
| `mov r3, r0` | `2 4 1` | `MOV_R_R`, register codes 4 and 1 |

## Notes

- The **Name** column is the C constant, not the mnemonic. Write `add`, not
  `addi`, and `mov`, not `movi`.
- **Opcode numbers have changed.** `PUSH_R2`, `POP_R2`, `SUBI`, `SUBI2`,
  `CMP_R_R`, `CMP_RI`, `JNZ` and `JZ` are new, and several older opcodes were
  renumbered (`EXIT` moved from 21 to 25). Bytes assembled by an older build do
  not run correctly: assemble from source again.
- `[addr]` loads read a **single byte** from memory into the register
  (zero-extended), not a word.
- `lea` with a plain register copies the register value; the `± p * q` forms
  compute `reg + p*q` or `reg - p*q` (`p` and `q` are 1-byte, assembler-checked).
- The CPU skips any opcode byte it does not recognise.
- What each instruction does to the flags is listed under
  [Flags](memory-and-registers#flags).
