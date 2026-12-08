jpeg-decoder 0.3.2 from crates.io (src/, licences, README; benches, tests
and examples left out), for xweb's `[patch.crates-io]`.

The one change: feature `xweb_no_threads`, which makes `select_worker` in
src/decoder.rs always choose the immediate worker, so decoding never starts
threads. On the board (one core, every thread's stack mapped in the
process's few MB) the threads only cost memory and time.
