---
title: C API
section: Reference
order: 7
---

# C API

Include the umbrella header to get everything:

```c
#include "samlike.h"
```

(`samlike.c` itself only includes the header, all implementation lives in
`cpu.c`, `opcodes.c`, `sammem.c` and `samcode/state.c`.)

## CPU lifecycle

```c
cpu_t cpu = sam_cpu_new();      // zeroed 32 KiB memory, ip = TEXT - 1
sam_cpu_emulate(&cpu);          // run until exit

samuint_t r0 = cpu.reg.v[REG_R0 - 1];    // register codes are 1-based
samint_t zf = cpu.flag.v[RF_ZF];         // flags are indexed directly
```

`sam_cpu_emulate()` sets `rsp` to the stack top and then loops
`_emulate_one()` until stopped, printing `stopped at ip=…` at the end.

There is also `sam_flags_new()` and the memory constructors
`sammem_new()` / `sammem_reg_new()`.

## Assembling from C

```c
char *code = read_file("tests/code.asm");   // your own file reader

cpu_t cpu = sam_cpu_new();
sc_state_t state = sc_new(code, (const char *)code, &cpu);

sc_preprocess(&state);  // records label addresses and sets the assembler state
sc_init();              // assembles the source into cpu.mem

sam_cpu_emulate(&cpu);
```

`sc_new()` asserts that its first two arguments are the same pointer, and
assembles from its own copy of the source. `sc_init()` aborts if
`sc_preprocess()` was not called first.

## Emitting instructions by hand

The `sam_opc_*()` encoders return a `si_ret` pointing at a **shared** static
instruction buffer. Copy each one into memory immediately with
`sam_cpu_append_insts()`, which returns the advanced pointer. This program adds
`5 + 4 + 3 + 2 + 1` in a loop:

```c
#include "samlike.h"

int main(void)
{
  cpu_t cpu = sam_cpu_new();
  samuchar_t *p = &cpu.mem.v[MEMORY_LOCATION_TEXT];

  p = sam_cpu_append_insts(sam_opc_movi(REG_R1, 5), p);        // 8192
  p = sam_cpu_append_insts(sam_opc_addrr(REG_R0, REG_R1), p);  // 8198, loop
  p = sam_cpu_append_insts(sam_opc_subi(REG_R1, 1), p);        // 8201
  p = sam_cpu_append_insts(sam_opc_cmpri(REG_R1, 0), p);       // 8204
  p = sam_cpu_append_insts(sam_opc_jnz(8198), p);              // 8207
  p = sam_cpu_append_insts(sam_opc_exit(), p);                 // 8210

  sam_cpu_emulate(&cpu);
  printf("r0 = %u\n", cpu.reg.v[REG_R0 - 1]);                  // r0 = 15
  return 0;
}
```

Compile it against the built library:

```sh
cc -I path/to/samlike main.c path/to/samlike/build/libsamlike.a
```

Do not hold onto the returned pointer across another encoder call, the
buffer is reused. By hand there are no labels, so you work out jump addresses
from the [instruction lengths](opcodes).

## Encoders

| Group | Functions |
|---|---|
| Moves | `sam_opc_movi`, `movrr`, `movrma`, `movrma_am`, `movrrma`, `movrrma_am` |
| Address | `sam_opc_lear`, `learpmaam`, `learmmaam` |
| Control | `sam_opc_jumpabs`, `jz`, `jnz`, `call`, `ret`, `nop`, `exit` |
| Stack | `sam_opc_pushr`, `pushr2`, `pushi`, `popr`, `popr2` |
| Arithmetic | `sam_opc_addrr`, `addi`, `addi2`, `subrr`, `subi`, `subi2` |
| Compare | `sam_opc_cmprr`, `cmpri` |

All are declared in `opcodes.h`; the assembler uses the same functions
internally. `sam_opc_pop` from earlier versions is gone, replaced by `popr` and
`popr2`.
