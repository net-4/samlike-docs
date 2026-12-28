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
sam_cpu_emulate(&cpu);          // run until exit / signals.stop
```

`sam_cpu_emulate()` sets `rsp` to the stack top and then loops
`_emulate_one()` until stopped, printing `stopped at ip=…` at the end.

There is also `sam_flags_new()` and the memory constructors
`sammem_new()` / `sammem_reg_new()`.

## Assembling from C

```c
char *code = read_file("tests/code.asm");

cpu_t cpu = sam_cpu_new();
sc_state_t state = sc_new(code, (const char *)code, &cpu);

sc_preprocess(&state);  // records label addresses and sets the assembler state
sc_init();              // assembles the source into cpu.mem

sam_cpu_emulate(&cpu);
```

`sc_init()` aborts if `sc_preprocess()` was not called first.

## Emitting instructions by hand

The `sam_opc_*()` encoders return a `si_ret` pointing at a **shared** static
instruction buffer. Copy each one into memory immediately with
`sam_cpu_append_insts()`, which returns the advanced pointer:

```c
samuchar_t *p = &cpu.mem.v[MEMORY_LOCATION_TEXT];
p = sam_cpu_append_insts(sam_opc_movi(5, 12), p);
p = sam_cpu_append_insts(sam_opc_addi(5, 11), p);
p = sam_cpu_append_insts(sam_opc_exit(), p);
```

Do not hold onto the returned pointer across another encoder call, the
buffer is reused. The encoders are declared in `opcodes.h`; the assembler
uses the same functions internally.
