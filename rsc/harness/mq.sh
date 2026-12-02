#!/usr/bin/env bash
# mq.sh: the merge queue, one round. The coordinator runs it; workers only
# append to the queue file.
#
#   Queue a branch head (a worker, after its fast check):
#     echo "rsc6/sema $(git rev-parse HEAD) S G150: the stack overflow" >> ~/.cache/rsc-queue/queue
#   One line per head: BRANCH SHA OWNER NOTE. A later line for the same
#   branch replaces an earlier one still waiting.
#
#   harness/mq.sh        one round: merge every waiting head onto the plan
#                        branch in a scratch worktree, run harness/gate.sh
#                        full there, and on PASS move the plan branch to
#                        the result (only if the plan hasn't moved meanwhile)
#   harness/mq.sh --status
#
# On a merge conflict that head is skipped ("conflict": its owner merges
# the plan head and queues again). On a gate FAIL with more than one head,
# the heads are retried in two halves, and those halves again, so the
# culprit is found and the rest land. The results go to ~/.cache/rsc-queue/log (one
# line per head) and status.md (the latest round, with the gate's lines).
# When the round changes rsc/runtime/*.c, the board's librsrt.a is rebuilt
# in the container first (runtime/build.sh gcc), as pack-board needs.
set -uo pipefail
Q=${RSC_QUEUE:-$HOME/.cache/rsc-queue}
PLAN=${RSC_PLAN:-t3/rust-subset-compiler-plan}
H=$(cd "$(dirname "$0")" && pwd)
REPO=$(git -C "$H" rev-parse --show-toplevel)
WT=$Q/wt
mkdir -p "$Q"
touch "$Q/queue" "$Q/log" "$Q/solo"

if [ "${1:-}" = --status ]; then
	cat "$Q/status.md" 2>/dev/null
	echo "waiting:"; cat "$Q/queue"
	echo "recent:"; tail -15 "$Q/log"
	exit 0
fi

mkdir "$Q/lock.d" 2>/dev/null || { echo "mq.sh: another round is running (or remove $Q/lock.d)" >&2; exit 3; }
trap 'rmdir "$Q/lock.d"' EXIT

# take the waiting heads (the newest line per branch); solo heads first, one at a time
mv "$Q/queue" "$Q/taking"; touch "$Q/queue"
cat "$Q/taking" >> "$Q/pending"; rm -f "$Q/taking"
touch "$Q/pending"
awk 'NF>=3 {last[$1]=$0; if (!($1 in seen)) {order[++n]=$1; seen[$1]=1}} END {for (i=1;i<=n;i++) print last[order[i]]}' "$Q/pending" > "$Q/pending.new"
mv "$Q/pending.new" "$Q/pending"
if [ -s "$Q/solo" ]; then
	# a retried head whose branch has a newer head waiting is dropped: the
	# newer head is gated instead
	head -1 "$Q/solo" | tr '\034' '\n' |
		awk -v P="$Q/pending" 'BEGIN {while ((getline l < P) > 0) {split(l, f, " "); if (f[2] != "") newer[f[1]] = f[2]}} !($1 in newer) || newer[$1]==$2' > "$Q/round"
	sed -i '' 1d "$Q/solo"
	[ -s "$Q/round" ] || { echo "mq.sh: a retried group was superseded by newer heads"; exit 0; }
else
	cp "$Q/pending" "$Q/round"; : > "$Q/pending"
fi
[ -s "$Q/round" ] || { echo "mq.sh: nothing queued"; exit 0; }

base=$(git -C "$REPO" rev-parse "$PLAN")
if [ ! -d "$WT" ]; then git -C "$REPO" worktree add -q --detach "$WT" "$base"; fi
cd "$WT" || exit 2
git reset -q --hard && git clean -qfd -e target
git checkout -q --detach "$base"
stamp=$(date '+%m-%d %H:%M')
merged=()
while read -r br sha owner note; do
	if ! git cat-file -e "$sha^{commit}" 2>/dev/null; then
		echo "$stamp $br $sha $owner: unknown commit" >> "$Q/log"; continue
	fi
	if git merge-base --is-ancestor "$sha" HEAD; then
		echo "$stamp $br $sha $owner: already in the plan" >> "$Q/log"; continue
	fi
	if git merge --no-ff -q -m "Merge $owner $br ${sha:0:8} into the plan (queue)

$note

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>" "$sha" > /dev/null 2>&1; then
		merged+=("$br $sha $owner $note")
	else
		files=$(git diff --name-only --diff-filter=U | tr '\n' ' ')
		git merge --abort
		if git merge-tree --write-tree "$base" "$sha" > /dev/null 2>&1; then
			# it merges onto the plan: the conflict is with a head earlier in
			# this round, which isn't in the plan yet. Next round, after it.
			echo "$br $sha $owner $note" >> "$Q/pending"
			echo "$stamp $br $sha $owner: conflicts ($files) with a head earlier in this round, not with the plan: retried next round" >> "$Q/log"
		else
			echo "$stamp $br $sha $owner: conflict ($files): merge the plan head and queue again" >> "$Q/log"
		fi
	fi
done < "$Q/round"
[ ${#merged[@]} -gt 0 ] || { echo "mq.sh: nothing merged"; exit 0; }
head=$(git rev-parse HEAD)

# the board's runtime (git ignores librsrt.a): built in the container when
# the worktree has none or a runtime source is newer, as pack-board checks
R=$WT/rsc/runtime
if [ ! -f "$R/librsrt.a" ] || [ -n "$(find "$R" -maxdepth 1 \( -name '*.c' -o -name '*.h' -o -name build.sh \) -newer "$R/librsrt.a")" ]; then
	(cd "$WT" && timeout 900 tcc/run-host.sh sh /native/rsc/runtime/build.sh gcc) > "$Q/runtime.log" 2>&1 || echo "mq.sh: the librsrt.a rebuild failed (runtime.log)" >&2
fi

"$WT/rsc/harness/gate.sh" full > "$Q/gate.txt" 2>&1
st=$?
{
	echo "## Round $stamp: $([ $st = 0 ] && echo PASS || echo FAIL)"
	echo
	echo "Base ${base:0:8}, result ${head:0:8}. Heads:"
	for m in "${merged[@]}"; do echo "- $m"; done
	echo
	echo '```'; cat "$Q/gate.txt"; echo '```'
} > "$Q/status.md"

if [ $st = 0 ]; then
	if git -C "$REPO" update-ref "refs/heads/$PLAN" "$head" "$base"; then
		for m in "${merged[@]}"; do echo "$stamp $m: LANDED in ${head:0:8}" >> "$Q/log"; done
		echo "mq.sh: landed ${head:0:8} (${#merged[@]} heads)"
	else
		# the plan moved: queue them again
		for m in "${merged[@]}"; do echo "$m" >> "$Q/pending"; done
		echo "mq.sh: the plan moved during the gate; requeued" >&2
	fi
elif [ ${#merged[@]} -gt 1 ]; then
	# halve: each half is retried as a group (one line of solo, heads
	# separated by \034), down to single heads
	half=$(( ${#merged[@]} / 2 ))
	why=$(grep FAIL "$Q/gate.txt" | head -1 | cut -c1-80)
	join() { local IFS=$'\034'; echo "$*"; }
	{ join "${merged[@]:0:$half}"; join "${merged[@]:$half}"; } >> "$Q/solo"
	for m in "${merged[@]}"; do echo "$stamp $m: gate FAIL in a group of ${#merged[@]} ($why); retrying in halves" >> "$Q/log"; done
	echo "mq.sh: FAIL with ${#merged[@]} heads; retried in halves" >&2
else
	echo "$stamp ${merged[0]}: gate FAIL ($(grep FAIL "$Q/gate.txt" | head -1 | cut -c1-80); status.md)" >> "$Q/log"
	echo "mq.sh: FAIL" >&2
fi
exit $st
