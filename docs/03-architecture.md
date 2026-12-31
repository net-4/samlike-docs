---
title: Architecture
section: Concepts
order: 3
---

# Architecture

`samlike` is one C static library with three layers, plus an assembler that
writes directly into the emulator's memory.

```mermaid
flowchart TD
    A["samcode source (.asm)"] -->|"sc_new() → sc_preprocess() → sc_init()"| B["samcode/state.c<br/>label/size prepass, then parser + codegen"]
    B -->|"writes bytes into CPU memory"| C["opcodes.c<br/>instruction encodings (sam_opc_*)"]
    C --> D["CPU memory<br/>32 KiB flat"]
    D --> E["sam_cpu_emulate()"] --> F["_emulate_one()<br/>fetch / decode / execute"]
```

## Modules

| File | Role |
|---|---|
| `cpu.h` / `cpu.c` | The emulator. `sam_cpu_new()` creates a CPU; `sam_cpu_emulate()` runs the loop; `_emulate_one()` fetches one opcode byte and dispatches on it. |
| `opcodes.h` / `opcodes.c` | The 29 opcodes. Each `sam_opc_*()` fills a shared 31-byte instruction buffer and returns it; `sam_cpu_append_insts()` copies it into memory. |
| `sammem.h` / `sammem.c` | Flat 32 KiB memory and the register file. See [Memory and registers](memory-and-registers). |
| `samcode/state.h` / `samcode/state.c` | The assembler. `sc_preprocess()` records label addresses and instruction/data sizes; `sc_init()` walks the source line by line and `_skil_data` / `_skil_text` emit bytes. |
| `samtypes.h` / `header.h` | Type aliases (`samint_t`, `samuint_t`, `samuchar_t`, …) and debug helpers. |
| `samlike.h` / `samlike.c` | Umbrella header including everything above. |

## The execution model

- The instruction pointer (`ip`) starts at `MEMORY_LOCATION_TEXT - 1` (8191),
  so the first fetch lands at address 8192.
- Each step reads one opcode byte, then consumes its operands from the byte
  stream. Operands are registers (1 byte, 1-based codes), 2-byte addresses, and
  1-byte or 4-byte numbers.
- Jumps and `call` set `ip` to one byte before the target, so the next fetch
  lands on it.
- `cmp` sets the [flags](memory-and-registers#flags), and `jz` / `jnz` branch
  on the zero flag.
- The memory endianness is a compile-time constant (`MEMORY_ENDIANNESS_BIG`
  by default, with a little-endian variant in the helpers).
- Only `exit` stops the loop. Unknown opcodes are ignored by the `default:`
  case, so a program that runs past its last instruction keeps going until it
  leaves memory and crashes.

## The assembler model

Assembly uses two source walks. `sc_preprocess()` first records labels and
computes their addresses; `sc_init()` then parses the file again and writes
machine code straight into CPU memory. Because labels are collected before
code generation, an instruction can refer to a label defined later. The current
section is tracked in `sc_state_t.cs` (`.data:` or `.text:`).

The first pass does not generate code. It works out each instruction's length
from its text, so the two passes must agree byte for byte. Where they disagree,
later labels point to the wrong address. Every instruction form agrees today;
a [`db` line over 255 bytes](roadmap#known-issues) does not.

There is no separate intermediate representation or object file, assembly
output *is* CPU memory.
