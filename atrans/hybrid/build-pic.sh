#!/bin/bash
set -euo pipefail
src=/native/atrans/hybrid
work=/work/atrans-hybrid
mkdir -p "$work"
cd "$work"
pic="-Os -fPIC -msingle-pic-base -mpic-register=r9 -mno-pic-data-is-text-relative -fno-stack-protector -ffunction-sections -fdata-sections"
(
    rm -rf musl
    cp -a /work/atrans-br/build/musl-[0-9]* musl
    cd musl
    make clean >/dev/null
    # The fixed-address thread pointer optimization assumes a v3 process.
    sed -i '/volatile char here;/,/^	return r;/c\	return __syscall(0xf0005, p);' src/thread/arm/__set_thread_area.c
    sed -i '/ldr r0,=__atrans_tp_word/,/1:.*mov ip,r7/c\	mov ip,r7' src/thread/arm/__aeabi_read_tp.S
    make -s -j8 CFLAGS="$pic" lib/libc.a
)
bin=$1
build() {
    local name=$1
    shift
    atrans-gcc $pic -static -nostdlib -Wl,--emit-relocs,--gc-sections,--build-id=none \
        -T "$src/pic.ld" "$src/start.S" "$@" -Wl,--start-group musl/lib/libc.a -lgcc -Wl,--end-group -o "$bin/$name"
    python3 "$src/fixups.py" "$bin/$name"
}
build hybrid-xmaze /native/extras/maze/xmaze.c
build hybrid-xpulse /native/extras/pulse/{xpulse,pulse_data}.c
build hybrid-cc -I/work/tcc-native-board -I/native/tcc/tinycc -DONE_SOURCE=1 /native/tcc/tinycc/tcc.c
python3 /native/atrans/check-atrans.py "$bin"/hybrid-{cc,xmaze,xpulse}

atrans-strip "$bin"/hybrid-{cc,xmaze,xpulse}
samples="$bin/../share/hybrid"
mkdir -p "$samples/lib" "$samples/maze"
install -m755 "$src/heavy.sh" "$samples/"
install -m644 /native/extras/lib/x11.h "$samples/lib/"
install -m644 /native/extras/maze/xmaze.c "$samples/maze/"
install -m644 /native/extras/samples/mandel.c "$samples/"
