---
title: Quickstart
section: Getting Started
order: 2
---

# Quickstart

## Build

`samlike` is C with CMake (minimum 3.21). From the root of the `samlike` repo:

```sh
cmake -S . -B build
cmake --build build
```

This produces:

- `build/libsamlike.a`, the static library (emulator + assembler)
- `build/tests/SAMLIKE_TEST_EXE`, the test program

## Run the test program

```sh
./build/tests/SAMLIKE_TEST_EXE ./tests/code.asm
```

The test program reads the `.asm` file, assembles it into a fresh CPU, prints
the assembled memory and label table, emulates it, then prints every register.
It has no assertions, it is a smoke test for eyeballing output.

The helper script `run_test.sh` does the same thing (it assumes `build/` already exists):

```sh
./run_test.sh
```

## Write a first program

Create `hello.asm`:

```asm
.data:
  msg: db "Hello, World!", 0

.text:
  mov r0, 5
  mov r1, r0
  mov r2, [msg]
  exit
```

Then run it through the test executable. `mov r2, [msg]` loads the first byte
of the string (`H`, 72) into `r2`, see [samcode](samcode) for the addressing modes.

> The current `tests/code.asm` smoke test calls a label defined later in the
> file, returns, and leaves `r0` set to `100`. See [Examples](examples).
