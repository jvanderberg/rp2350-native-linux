# How rsc is built: agents, a merge queue and an oracle

rsc is written by a team of AI agents working in parallel on one Mac. One
agent coordinates, and one worker owns each area of the compiler. Workers
choose their own work from a shared backlog. A merge queue lands their
commits after a full gate, and rustc is the oracle for every result. The
user sets scope and the hard budgets. This document describes that process,
the files that run it, and the rules that keep it working.

For the compiler itself, see [rsc/README.md](../rsc/README.md) and
[rsc/CONTRIBUTING.md](../rsc/CONTRIBUTING.md). The test harness is described
in [rsc/harness/README.md](../rsc/harness/README.md).

## The shape of it

```
 user ── scope, budgets, board decisions
   │
 coordinator ── triages items, watches the queue, approves budget overruns
   │
 ~/.cache/rsc-queue/items/*.md        (the backlog: one file per item)
   │  workers take their own items, highest priority first
   ▼
 S  L  C  B   builders, one branch each ── fast check ── append to queue
 A  P         research: repros, causes, designs ── file items
 Z            fuzzer ── files finds as items
   │
 ~/.cache/rsc-queue/queue             (heads waiting to land)
   ▼
 mq.sh: merge the heads onto the plan branch, run gate.sh full,
        move the plan branch on PASS, bisect on FAIL
   ▼
 the plan branch ── a PR to main when the user asks
```

Nothing is dispatched. A worker never waits for a task or an approval in
the normal flow. It takes the next item it owns, does it, checks it, and
queues it.

## Roles

| Role | Owns | Builds code? |
|---|---|---|
| **Coordinator** | The backlog's triage (owner, priority), the queue's health, budget check-ins, infrastructure (`harness/mq.sh`, `gate.sh`, `heavy.sh`), board smoke tests | Infrastructure only |
| **S**, sema | Parsing, name resolution, types, traits, method resolution | Yes |
| **L**, std | std-lite, the subset std in `rsc/std/` | Yes |
| **C**, codegen | Lowering, register allocation, the ELF writer, `.rmeta`, the C runtime, memory, armrun | Yes |
| **B**, borrowck | Moves, initialization, NLL loans, drop elaboration | Yes |
| **A**, coverage | The coverage audit (probes of common Rust), and research packages for builder items | No, unless an item says so |
| **P**, ports | Small real programs ported to the subset, and research packages | No, unless an item says so |
| **Z**, fuzz | The differential fuzzer; each find is filed as an item | Fuzz runs only |

Each worker runs in its own git worktree, on its own branch (`rsc6/sema`,
`rsc6/std`, ...). Bigger one-off jobs get their own top-level thread with a
written brief, such as porting a real program (`extras/rust/mc`,
`extras/rust/pulse`), publishing to GitHub, or a design package. Each writes
its own report for the user.

An agent can be replaced at any time. A fresh agent gets the same role prompt
and finds its state in the item files and its branch, so nothing important
lives only in a conversation.

## The backlog: item files

Each piece of work is one Markdown file, `~/.cache/rsc-queue/items/G<n>.md`:

```
id: G<n>
owner: S
priority: 2
status: todo
package: alias-output-lifetime
title: false reject: E0106 for a type alias in a signature (io::Result<H<'a, T>>)
filed: 12-01 19:47 by L

measured: board text +632 B (679084 -> 679716); gate fast run-pass borrowck PASS
sha: 2047ef8d...
touches: rsc/src/sema/collect.rs, tests/run-pass/alias_output_lifetime*.rs
note (M): triaged P2 todo
```

- `new-item.sh OWNER "title" [package]` files one and prints its id. An
  atomic `mkdir` makes ids unique across agents. It starts at
  `status: new`, and the coordinator triages it: it sets the owner,
  `priority` (1 is highest) and `status: todo`.
- **Statuses:** `new` (untriaged), `todo`, `doing`, `blocked` (with a
  `blocked:` line saying on what), `queued` (with `sha:`), `landed`,
  `deferred` (known, not worth it now), `excluded` (out of scope), `dropped`,
  `duplicate`.
- `package:` names a research directory, `~/.cache/rsc-share/<dir>/`. It holds
  a minimal repro, rustc's output, rsc's output, the cause at file:line and
  often a draft patch. Research agents write these ahead of the builders.
- A worker takes its own lowest-priority-number `todo` item, sets `doing`,
  and does one item at a time.

**The ranking** decides priority, and every size trade-off:

1. **Wrong code**: rsc accepts a program and produces different output from rustc. Always first.
2. **False rejects**: rsc rejects a program rustc accepts.
3. **Board size**: the compiler's own text on the board, and its compile memory.
4. **Missed errors**: rsc accepts a program rustc rejects.

A missed error is worth fixing only when the fix is small, about 300 B of
board text. Board size outranks missed errors, while false rejects still
get fixed even when they cost bytes.

## The oracle

Every test compares rsc with rustc, never with a hand-written expectation.

- The oracle is the pinned rustc building for `armv7-unknown-linux-musleabi`:
  32-bit Arm, static, so `usize`, overflow and layout match the board's.
  Expected output is blessed from it (`harness/run.sh --bless`), never from
  the 64-bit host rustc.
- Both programs run under **armrun**, an Arm Linux user-mode emulator on
  Unicorn (`rsc/harness/armrun/armrun.c`). It implements the syscalls the
  board's musl uses, including threads, futexes, signals and terminal
  ioctls. When armrun can't run a valid program, that's a gap like any
  other, and it gets an item.
- `harness/compare.py` compares stdout (floats as values), the exit status
  class (0, 101 for a panic, other) and the panic location.

## The gate

`rsc/harness/gate.sh` runs everything with one exit status.

| Area | What it checks |
|---|---|
| `cargo-test` | The library's unit tests, with default and `--no-default-features` builds |
| `thumb` | The library builds for the board (`thumbv7m-none-eabi`) |
| `run-pass` | Every `tests/run-pass` program: rsc's output against the oracle's |
| `v0` | The same, with the register allocator off |
| `borrowck` | Accept/reject tests against rustc, reporting false rejects and missed errors (the missed ones that are known are listed in `KNOWN.md`) |
| `std` | `std-tests/`: std-lite under rustc, against the real std |
| `llt` | Lowering and linking |
| `armrun` | armrun's own tests, such as its threads |
| `bench` | Compile speed (reported, never fails) |
| `pack` | The board binary, with its text against the 768 KiB budget |
| `memcheck` | Each run-pass program's compile peak on the board's memory model. Programs of 200 lines or fewer fail over 2,560 KiB; larger ones are only reported |

- **`gate.sh fast AREA...`** is a worker's check before queueing: cargo test
  plus the areas the change reaches. A std change runs `std run-pass`, and a
  `std_*` test needs the `std` area too. The worker reads the gate's own
  exit status: a FAIL piped into `tail` and then queued is a common mistake.
- **`gate.sh full`** is the merge queue's gate: every area, failing fast.

## The merge queue

A worker queues a head with one line:

```
echo "rsc6/sema $(git rev-parse HEAD) S G255: alias lifetimes in signatures" >> ~/.cache/rsc-queue/queue
```

One line per head, as `BRANCH SHA OWNER NOTE`. A later line for the same
branch replaces an earlier one that is still waiting, so a worker queues its
newest head and keeps working.

`rsc/harness/mq.sh` runs one round:

1. It takes every waiting head and merges them onto the plan branch in a
   scratch worktree, `~/.cache/rsc-queue/wt`. A head that conflicts only with
   an earlier head in the same round goes back to `pending` for the next
   round. A head that conflicts with the plan itself is reported as
   `conflict (files)`, and its owner merges the plan and queues again at
   once, without a second fast check: the plan moves faster than a fast
   check runs.
2. When the round changes the C runtime, it rebuilds `librsrt.a` first.
3. It runs `gate.sh full` once for the whole group.
4. **On PASS**, it moves the plan branch to the result, but only if the
   plan hasn't moved meanwhile. **On FAIL** with several heads, it retries
   them in two halves through the `solo` list, and halves those again, so
   the culprit is isolated and the rest land. A retried head whose branch
   has a newer head waiting is skipped as superseded.
5. It writes one line per head to `log` (`LANDED in X`, `conflict`, or
   `FAIL in a group of N`), and the round's gate output to `status.md`.

`loopd.sh` runs rounds forever as a detached process. Its pid is in
`loopd.pid`, and a round runs whenever `queue`, `pending` or `solo` is
non-empty. It's detached so that nothing in a conversation can pause it: a
question to the user, a context reset, or a tool's background-task limit.

Workers read the log for their own sha. On `LANDED`, they set the item to
`landed`. On a conflict or FAIL, that becomes their next item.

## Budgets and check-ins

The user sets the hard limits, and the gate enforces them:

- **Board text:** the compiler's text on the board stays within 768 KiB.
- **Compile memory:** a program of 200 source lines or fewer compiles on the
  board within a 2.5 MB total peak. Larger programs are reported, and nobody
  optimizes for them.

Inside those limits, a few soft rules keep growth deliberate:

- **Estimate first.** Before starting an item, the worker sends the
  coordinator a one-line estimate of its board text cost. The estimate can
  be rough.
- **Check in on overruns.** If the measured cost is more than 500 B, or more
  than twice the estimate, the worker checks in before queueing, with the
  cuts it already tried. The coordinator either accepts it, asks for one
  specific cheaper alternative within a time box, or defers the item.
- **std's import heap.** A std change that adds more than 8 KiB to hello's
  compile heap checks in first. Every std module costs every compile,
  because std's metadata is decoded at the start.
- **Measured, not guessed.** Each item records a `measured:` line: the text
  before and after, and for std or memory items the import heap and peak
  memory.
- **Compare instructions, not seconds.** On the shared Mac, speed is
  compared in instructions retired (`/usr/bin/time -l`). Wall-clock time
  varies too much with load.

## The shared machine

Seven agents share a 10-core Mac, so heavy work is rationed.

- **`heavy.sh CMD`** (`~/.cache/rsc-heavy/heavy.sh`, shared by every
  worktree) runs a heavy step in one of three slots, and only while the 1-minute load
  is under its limit. A fourth slot is reserved for the merge queue
  (`HEAVY_LABEL=mq`), so worker checks never starve the critical path. A
  `heavy.sh` inside a slot runs its command directly.
- Inside a slot: `RUST_TEST_THREADS=3 CARGO_BUILD_JOBS=3 JOBS=3`.
- The fuzzer runs only while the 1-minute load is under 8.
- **Never `pkill -f` or `killall`:** a pattern kill once killed other
  workers' gate runs. An agent stops only processes it started.
- **Never `cargo fmt`:** it reformats the whole crate, which means everyone's
  files.
- **Never edit a running shell script.** `sh` reads scripts incrementally,
  so replace one by writing a new file and moving it into place.

## Research, fuzzing, coverage and ports

The builders fix gaps. The other agents find them, and say precisely where
each one is.

- **Research packages (A, P):** they claim an unpackaged builder item with
  `research: A`, and write `~/.cache/rsc-share/<dir>/`: the repro, rustc's
  output, the cause at file:line, and a draft patch or design. A
  multi-item feature, such as threads, starts with a design package. That
  package splits the feature into items per owner, with size estimates
  and an order.
- **The fuzzer (Z)** generates valid programs, compiles each with both
  compilers, and files every difference as an item, with a reduced repro.
  It also tracks code bloat: functions whose object code is far larger than
  their source.
- **The coverage audit (A)** keeps a matrix of common Rust features as small
  probes, run against each new plan head. The result is
  [rsc-coverage.md](rsc-coverage.md).
- **Ports (P, and one-off threads)** port real programs: small ones as
  `tests/ports`, and larger ones like `extras/rust/mc` (about 6,700 lines)
  and `extras/rust/pulse`. Each port first runs correctly under rustc on
  the host, and only then compiles with rsc, so every difference is rsc's.
  The port keeps a `GAPS.md`, files each gap as an item, and works around
  it with a `// rsc gap` comment until the fix lands.

## The board

The board is the real test, and it's shared and fragile.

- Agents reach it only over SSH (`root@rp2350.local`). Files go over as
  `ssh ... 'tar -xf -' < file.tar`, since scp doesn't work. Scratch space is
  on the SD card (`/mnt/sd`, never `/tmp`), and an agent checks that the
  card is mounted rather than mounting it.
- Nothing flashes the board or attaches a debugger unless the user says so.
  A reboot over SSH also needs the user's OK each time, since other sessions
  use the board.
- **Memory before every compile.** `cat /proc/atrans` shows the memory
  pool's largest free block. A compile needs about its data block plus
  200 KiB in one piece. Starting one with too little free once hung the
  whole board. Large compiles are done after a fresh boot.
- **Smoke tests:** `rsc/harness/pack-board.sh` builds the board tree (rsc
  with `std.rmeta`, `libstd.a` and `librsrt.a`), and
  `harness/board-run.sh` (installed as `rsc/tests/board-run.sh`) with test
  names compiles each test with rsc on the board, runs
  it, and compares it with the oracle's results. The board's compile peaks
  come from `-Z time-passes`.

## The coordinator's job

The coordinator monitors and tweaks. It doesn't hand out work or approve
routine changes.

- **Every 20 minutes:** checks that `loopd` is alive and the queue is
  moving, reads the log, and triages new items: owner, priority, or
  deferred or excluded.
- **Watches the workers.** An idle worker with items is woken, and a worker
  that is the bottleneck has an item moved to an idle one. A worker that
  missed its items because of how it polls gets its poll fixed.
- **Answers check-ins** with a decision, and often one cheaper alternative
  to measure first.
- **Fixes the infrastructure,** through the queue like any other change,
  on its own branch.
- **Takes scope to the user.** When the backlog runs dry, the coordinator
  asks the user what's next, with concrete options, instead of letting
  workers idle or inventing scope. Out-of-scope features (for example
  128-bit integers, `macro_rules`, async) are recorded as excluded, and no
  one builds them.
- **Relays between workers.** Workers don't message each other directly.

## Rules that came from mistakes

- **Never put a blocking question in front of the loop.** The queue must
  keep running while a question waits for the user, which is why `loopd`
  is detached.
- **Workers don't stop when they run out of items.** They wait 20 minutes in
  the background and look again, because new items arrive all the time.
- **A worker's poll includes its own items,** not only other owners' items
  that need research.
- **A memory number has to be measured the way the board measures it.**
  armrun needs `RSC_TMP` set, or it reads about 250 KiB high. A single
  peak can jump by a growth step of the kernel's memory block without any
  real change, so compare the need and the heap, not only the total.
- **Approved board work isn't handed back to the user.** When the user
  approves a board or kernel change, it's carried out by whoever owns that
  part, never returned to the user as a to-do.
- **Quote a commit only after reading it from git.**
- **Docs describe the present.** Item numbers and history belong in git and
  the item files, not in the docs.

## Appendix: the queue directory

`~/.cache/rsc-queue/` sits outside the repo, so every worktree shares it:

| File | What |
|---|---|
| `README.md` | The workers' process: the rules above, as instructions |
| `agent-prompt.md` | The role prompt that starts (or replaces) a worker |
| `items/*.md`, `ids/`, `next-g` | The backlog, and the id allocator |
| `new-item.sh` | Files an item |
| `queue`, `pending`, `solo`, `round` | Heads waiting, held for the next round, waiting for a retry in halves, and in the current round |
| `log`, `status.md`, `loop.log` | One line per head, the latest round's gate, and one line per round |
| `loopd.sh`, `loopd.pid`, `lock.d` | The detached loop, and the round lock |
| `wt/` | The queue's own worktree, where merges and gates run |

`new-item.sh`:

```sh
#!/bin/sh
# new-item.sh OWNER "TITLE" [PACKAGE]: file a new work item; prints its id.
Q=${RSC_QUEUE:-$HOME/.cache/rsc-queue}
owner=$1 title=$2 pkg=${3:-}
n=$(cat "$Q/next-g" 2>/dev/null || echo 157)
while ! mkdir "$Q/ids/G$n" 2>/dev/null; do n=$((n + 1)); done
echo $((n + 1)) > "$Q/next-g"
cat > "$Q/items/G$n.md" <<ITEM
id: G$n
owner: $owner
priority: 3
status: new
package: $pkg
title: $title
filed: $(date '+%m-%d %H:%M') by ${RSC_AGENT:-?}

ITEM
echo "G$n"
```

`loopd.sh` (the copy in use sets `MQ` to the coordinator worktree's
`mq.sh`):

```sh
Q=${RSC_QUEUE:-$HOME/.cache/rsc-queue}
if [ -f "$Q/loopd.pid" ] && kill -0 "$(cat "$Q/loopd.pid")" 2>/dev/null; then echo "loopd.sh: already running" >&2; exit 1; fi
echo $$ > "$Q/loopd.pid"
MQ=${MQ:?the path to rsc/harness/mq.sh in the coordinator's worktree}
while :; do
	if [ -d "$Q/lock.d" ]; then sleep 30
	elif [ -s "$Q/queue" ] || [ -s "$Q/pending" ] || [ -s "$Q/solo" ]; then
		git -C "$(dirname "$(dirname "$(dirname "$MQ")")")" checkout -q --detach t3/rust-subset-compiler-plan 2>/dev/null
		t=$(date +%H:%M); r=$(GATE_FAILFAST=1 HEAVY_LABEL=mq "$MQ" 2>&1 | tail -1)
		echo "$t-$(date +%H:%M) $r" >> "$Q/loop.log"
	else sleep 60; fi
done
```

Start it with `nohup ~/.cache/rsc-queue/loopd.sh >/dev/null 2>&1 &`, and
stop it by killing its pid when the queue is empty and no round holds
`lock.d`.
