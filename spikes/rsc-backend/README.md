# SCRATCH: backend spikes for the Rust-subset compiler

Throwaway feasibility checks behind the backend recommendation in
[docs/rust-compiler-plan.md](../../docs/rust-compiler-plan.md). Nothing
builds or ships from here; delete the directory once the compiler has its
own tests.

- `mkobj.py`: writes an ELF32 ARM relocatable object by hand (Thumb-2 code,
  MOVW/MOVT, THM_CALL and ABS32 relocations, mapping symbols, build
  attributes), as a direct backend would. `c_helper.c` calls back into it.
- `gen_c.py`: C shaped like the output of an IR-to-C backend, to time the
  board's tcc on it and compare its code with gcc's.
- `memtrace.py`: peak heap from `qemu-arm -strace` (brk plus anonymous mmaps).
- `run.sh`: runs all of them under qemu-arm (see its header).
