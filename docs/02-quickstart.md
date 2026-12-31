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

The default is a debug build, which prints a trace of every line it assembles
and every instruction it runs: over 1,000 lines for the test program. For quiet
output, configure with the release build type instead:

```sh
cmake -S . -B build -DCMAKE_C_FLAGS=-DSAMLIKE_BUILD_TYPE=2
cmake --build build
```

## Run the test program

```sh
./build/tests/SAMLIKE_TEST_EXE ./tests/code.asm
```

The test program reads the `.asm` file, assembles it into a fresh CPU, prints
the start of memory and the label table, runs the program, then prints every
register. Registers are numbered by their
[register code](memory-and-registers#registers), so line `1` is `r0`. The
register dump starts like this:

```text
stopped at ip=8231
1 = 55
2 = 89
3 = 0
4 = 34
```

`r0 = 55` is the 10th Fibonacci number, see [Examples](examples). The program
has no assertions, so it is a smoke test for checking output by eye. The
`tests/` folder holds [more programs](examples#test-programs) to run the same
way. `ctest` does not work yet: it starts the test program without a file, and
it crashes.

The helper script `run_test.sh` rebuilds and runs the same program (it assumes
`build/` is already configured):

```sh
./run_test.sh
```

## Write a first program

Create `hello.asm`:

```asm
.data:
  msg: db "Hello, World!", 0

.text:
  mov r0, 0           ; total
  mov r1, 5           ; counter

loop:
  add r0, r1          ; total = total + counter
  sub r1, 1
  cmp r1, 0
  jnz loop            ; repeat until the counter is 0

  mov r2, [msg]       ; first byte of the string
  exit
```

Run it with the test program. It ends with `r0 = 15` (line `1`) and `r2 = 72`,
the letter `H` (line `3`).
