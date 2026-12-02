#!/bin/bash
# SCRATCH: throwaway feasibility spikes for docs/rust-compiler-plan.md (the
# backend question). Not part of any build.
#
# run.sh: inside rp2350-native-tcc (tcc/run-host.sh), with ROOT set to the
# board's tcc root as for tcc/native-test.sh (out/tcc-root copied into the
# volume, out/atrans-sysroot.tar.gz unpacked in its usr/lib/atrans):
#   ROOT=/work/DIR tcc/run-host.sh bash /native/spikes/rsc-backend/run.sh
# An eembc/coremark checkout at /work/coremark (COREMARK; run-host.sh passes
# only its own variables, so the default is what counts) adds the qemu-to-board
# speed calibration.
set -u
R=${ROOT:?ROOT=the board tcc root}
Q="qemu-arm -L $R"
TCC="$Q $R/usr/bin/tcc"
S=$(cd "$(dirname "$0")" && pwd)
W=/work/rsc-spike-w; rm -rf $W; mkdir -p $W; cd $W
cp $S/*.py $S/*.c .
export OBJDUMP=arm-none-eabi-objdump READELF=arm-none-eabi-readelf
best() {	# best() N CMD...: the best wall time of N runs, in seconds
	python3 -c 'import subprocess,sys,time
n=int(sys.argv[1]); b=1e9
for _ in range(n):
    t=time.time(); subprocess.run(sys.argv[2:],check=True); b=min(b,time.time()-t)
print("%.3f" % b)' "$@"
}
text() { arm-none-eabi-size -A "$1" | awk '$1==".text"{print $2}'; }

echo "== 1. the board's tcc links a hand-made ELF .o (no assembler involved)"
python3 mkobj.py hand.o
$TCC -c c_helper.c -o c_helper.o && $TCC -o hand hand.o c_helper.o && echo "link: ok"
$Q ./hand; echo "exit status $? (want 42)"
arm-none-eabi-readelf -lW hand | grep -E "LOAD|Entry"
# without -g tcc writes no symbol table, so check-atrans can't check the code
$TCC -g -o handg hand.o c_helper.o && python3 /native/atrans/check-atrans.py handg
$Q -strace $R/usr/bin/tcc -o hand hand.o c_helper.o 2> l.strace
echo "link: $(python3 memtrace.py l.strace), $(best 5 $Q $R/usr/bin/tcc -o hand hand.o c_helper.o) s"

echo "== 2. assembly in the board's tcc"
printf '\t.thumb\n\t.text\n\tmov r0, r1\n' > a.S
$TCC -c a.S -o a.o 2>&1 | tail -1
printf 'int f(void){ __asm__("nop"); return 0; }\n' > ia.c
$TCC -c ia.c -o ia.o 2>&1 | tail -1

echo "== 3. tcc -c on IR-shaped C (time is qemu-arm on the host)"
for n in 50 200 800; do
	python3 gen_c.py $n g$n.c
	$Q -strace $R/usr/bin/tcc -c g$n.c -o g$n.o 2> g$n.strace
	printf "%4d fns, %6d lines, %7d bytes of C: %s, %s s; .text %s bytes\n" $n \
		$(wc -l < g$n.c) $(wc -c < g$n.c) "$(python3 memtrace.py g$n.strace)" \
		"$(best 3 $Q $R/usr/bin/tcc -c g$n.c -o g$n.o)" "$(text g$n.o)"
done
{ echo '#include <stdio.h>'; cat g50.c; } > h50.c
$Q -strace $R/usr/bin/tcc -c h50.c -o h50.o 2> h50.strace
echo "g50 with <stdio.h>: $(python3 memtrace.py h50.strace)"
cat > rt.c <<'EOF'
typedef struct { int *ptr; unsigned len, cap; } Vec;
void rs_panic_bounds(unsigned i, unsigned l, const char *s) { for (;;); }
void rs_panic_overflow(const char *s) { for (;;); }
void rs_vec_push(Vec *v, int x) {}
void rs_vec_drop(Vec *v) {}
void rs_print_i32(int x) {}
int main(void) { return 0; }
EOF
$TCC -c rt.c -o rt.o
$Q -strace $R/usr/bin/tcc -o g800 g800.o rt.o 2> link.strace
echo "link of g800.o ($(stat -c %s g800) byte exe, no TCC_LINK_SCRATCH): $(python3 memtrace.py link.strace)"

echo "== 4. code size of g200.c: the board's tcc against gcc"
for o in O0 O1 Os O2; do
	arm-none-eabi-gcc -mthumb -march=armv7-m -mfloat-abi=soft -$o -c g200.c -o gcc$o.o
	echo "gcc -$o: .text $(text gcc$o.o)"
done
echo "tcc    : .text $(text g200.o)"

COREMARK=${COREMARK:-/work/coremark}
if [ -d "$COREMARK" ]; then
	echo "== 5. CoreMark under qemu-arm (board: tcc 163, gcc -O2 850; docs/performance.md)"
	cd "$COREMARK"
	SRC="core_list_join.c core_main.c core_matrix.c core_state.c core_util.c posix/core_portme.c"
	D="-Iposix -I. -DPERFORMANCE_RUN=1 -DMEM_METHOD=MEM_STATIC -DUSE_FORK=0 -DUSE_PTHREAD=0 -DSEED_METHOD=SEED_ARG"
	$TCC $D -DFLAGS_STR='"tcc"' $SRC -o $W/cm-tcc
	G=/work/atrans-br/host/bin/arm-atrans-linux-musleabi-gcc
	[ -x $G ] && $G -O2 $D -DFLAGS_STR='"O2"' $SRC -o $W/cm-gcc
	for b in cm-tcc cm-gcc; do
		[ -x $W/$b ] && echo "$b: $($Q $W/$b 0x0 0x0 0x66 20000 7 1 2000 | grep Iterations/Sec)"
	done
fi
