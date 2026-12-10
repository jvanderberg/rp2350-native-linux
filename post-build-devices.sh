#!/bin/sh
# Buildroot post-build, after post-build.sh (TARGET_DIR is $1): the root
# filesystem in flash (squashfs + tmpfs overlay), /home on flash, the
# network, the SD card and the services.
set -e
T=$1

# ---- programs built elsewhere: the image's hook ---------------------------------
# Trees under out/ (seen here as /out) are copied over the root
# filesystem as they are, when present:
#   atrans-root/  ATRANS programs from the userland build (atrans/:
#                 dropbear, tmux, mc, ...), e.g. atrans-root/usr/bin/tmux
#   tcc-root/     the C compiler (tcc/): tcc-root/usr/bin/tcc,
#                 tcc-root/usr/lib/tcc/..., headers
#   pins-root/    the pin tools (pins/): libgpiod tools, i2c-tools,
#                 spidev_test, libpio and pioasm, MicroPython, examples
# Re-run `run-build.sh rootfs` after changing them; load.sh then flashes the
# new squashfs (it flashes it only when it differs from the board's).
# Buildroot keeps target/ between builds, so the files the last build copied
# are listed (devices-hook.list in the output directory) and removed first:
# a tree taken away, or a file dropped from one, leaves the image. (A file
# that replaced one of Buildroot's, such as busybox's less, is then gone
# until that package is reinstalled.)
L=${BASE_DIR:-$T/..}/devices-hook.list
if [ -f "$L" ]; then
  while IFS= read -r f; do rm -f "$T/$f"; done < "$L"
  rm -f "$L"
fi
for d in /out/atrans-root /out/tcc-root /out/pins-root; do
  [ -d "$d" ] || continue
  (cd "$d" && find . ! -type d) >> "$L"
  # --remove-destination: a busybox applet link in the way (less, clear) is
  # replaced; plain cp would write through it, over /bin/busybox.
  # Times and links only: a macOS ACL on a file in out/ comes through the
  # bind mount as a POSIX ACL, and copying it (-a, or --preserve=mode, which
  # carries ACLs) can leave files such as S50dropbear and claude-guest-mcp at
  # mode 0600. Without it each file gets its source mode less the umask.
  umask 022
  cp -R -d --preserve=timestamps,links --remove-destination "$d"/. "$T"/ &&
    echo "post-build-devices: added $d"
done

mkdir -p "$T/overlay" "$T/rom" "$T/home" "$T/mnt/sd" "$T/xip" "$T/sram"

# ---- the shell and the interactive applets: ATRANS ---------------------------------
# Anything that grows has to be movable and swappable: an ATRANS process
# lives in one block that the ATRANS pool can compact and swap can write to
# the SD card, while an FDPIC process's memory stays where it was put. So
# /bin/sh and every applet link go to busybox-atrans (the userland build's
# busybox-atrans.sh: ash, with real fork), and login shells, telnet, SSH and
# tmux sessions, sh -c and the init scripts all run as ATRANS. The FDPIC
# busybox (its text run in place) keeps PID 1 (/sbin/overlay-init, init) and the
# small fixed daemons below. Real programs (less, clear from the userland
# build) are left as they are.
if [ -x "$T/usr/bin/busybox-atrans" ]; then
  keep=" /sbin/init /linuxrc /sbin/getty /bin/login /sbin/udhcpc "
  n=0
  while read -r l; do
    case $keep in *" $l "*) continue;; esac
    if [ -L "$T$l" ]; then
      case $(readlink "$T$l") in *busybox*) ;; *) continue;; esac
    elif [ -e "$T$l" ]; then
      continue
    fi
    mkdir -p "$T${l%/*}"
    ln -sfn /usr/bin/busybox-atrans "$T$l"
    n=$((n + 1))
  done < "$T/usr/share/busybox-atrans.links"
  echo "post-build-devices: $n applet links to busybox-atrans"
fi

# reboot [config|bootsel] [OPTION]...: BusyBox's reboot; "config" first asks
# the boot stub for its setup screen on the next boot, "bootsel" for the
# bootrom's USB BOOTSEL mode (/proc/rp2350/next_boot,
# linux/mach-rp2350/board.c). Replaces the applet link. busybox-atrans has
# no reboot applet (atrans/busybox-atrans.config), so its shell runs this
# script; the FDPIC busybox's applet does the reboot.
rm -f "$T/sbin/reboot"
cat > "$T/sbin/reboot" <<S
#!/bin/sh
# reboot [config|bootsel] [OPTION]...: BusyBox's reboot. "config" first
# asks the boot stub to open its setup screen (on the USB console) on the
# next boot; "bootsel" to go to the bootrom's USB BOOTSEL mode, for
# picotool or a UF2 copy.
case "\${1-}" in
config|bootsel)
	echo "\$1" > /proc/rp2350/next_boot || exit 1
	shift;;
esac
exec /bin/busybox reboot "\$@"
S
chmod 755 "$T/sbin/reboot"

# ---- PID 1: the overlay on the squashfs root -------------------------------------
cat > "$T/sbin/overlay-init" <<'S'
#!/bin/busybox sh
# PID 1 on the read-only squashfs root (mtd1, flash at 0x10400000): put a
# tmpfs overlay on top of it, mount /home, move into the overlay and start
# BusyBox init there. Changes outside /home and /root last until reboot;
# the squashfs stays visible at /rom. FDPIC busybox's hush (/bin/sh is the
# ATRANS ash). The overlay's tmpfs is bounded to 1 MiB.
# the kernel starts init without PATH, and uClibc's default lacks /sbin
export PATH=/sbin:/usr/sbin:/bin:/usr/bin
# boot markers in the kernel log, timestamped there (echo is a builtin)
mark() { echo "overlay-init: $1" > /dev/kmsg; }
mark start
# Every exec here costs the text it loads. /bin/mount and the other applet
# links are busybox-atrans, whose 470 KiB of text would come out of the
# squashfs at each exec (nothing keeps it loaded yet), so the commands go to
# the FDPIC busybox, $bb: the squashfs copy until the xip romfs is mounted,
# then the romfs's copy, run in place. Nor is there any $(...): hush on
# nommu runs it in a shell re-executed from the squashfs.
bb=/bin/busybox
mount() { $bb mount "$@"; }
umount() { $bb umount "$@"; }
mkdir() { $bb mkdir "$@"; }
dd() { $bb dd "$@"; }
cp() { $bb cp "$@"; }
rm() { $bb rm "$@"; }
pivot_root() { $bb pivot_root "$@"; }
printf() { $bb printf "$@"; }
grep() { $bb grep "$@"; }
mount -t proc proc /proc
# mtd NAME: sets m to the MTD device named NAME (physmap names its devices
# after the node: "10200000.xip"), or to "".
mtd() {
  m=
  while IFS=': ' read -r dev _ _ name; do
    name=${name#\"}; name=${name%\"}
    case $name in "$1"|*."$1") m=$dev; return;; esac
  done < /proc/mtd
}
# The xip romfs in flash (mtd "xip", mkxiprom.py, load.sh): each file it
# holds is bound over the same path, so shared libraries and big programs
# run their text in place from flash instead of a copy in RAM. Only if its
# stamp matches the one built with this squashfs. Bound over the squashfs
# root first, uClibc's two files first of all, so that the commands from
# the third one on run entirely in place; then over the overlay below. The
# romfs's busybox runs them only if the romfs has one (xiprom.list).
mark "xip romfs"
mtd xip; x=$m; xip=
if [ -n "$x" ] && mount -t romfs -o ro "$x" /xip 2>/dev/null; then
  a=; b=
  read -r a < /xip/.stamp; read -r b < /etc/xiprom.stamp
  if [ -n "$a" ] && [ "$a" = "$b" ]; then
    xip=1
    [ -x /xip/bin/busybox ] && bb=/xip/bin/busybox
    while read -r f; do mount --bind "/xip$f" "$f"; done < /etc/xiprom.list
  else
    umount /xip
    echo "overlay-init: the xip romfs doesn't match this root filesystem; not using it"
  fi
fi
mount -t tmpfs -o mode=0755,size=1m tmpfs /overlay
mkdir /overlay/upper /overlay/work /overlay/root
mount -t overlay -o lowerdir=/,upperdir=/overlay/upper,workdir=/overlay/work overlay /overlay/root
cd /overlay/root
if [ -n "$xip" ]; then
  mount --bind /xip xip
  while read -r f; do mount --bind "xip$f" ".$f"; done < etc/xiprom.list
fi
mark "overlay mounted"
# busybox's text in SRAM (mtd "sram-text", tests/sramload.c), where every
# exec from now on, init's included, runs it in place; if it doesn't fit
# (with the kernel's hot code in SRAM), the romfs copy bound above runs
mark "sram text"
mtd sram-text; s=$m
[ -n "$s" ] && sramload bin/busybox "/dev/$s" >/dev/null &&
  mount -t romfs -o ro "$s" sram && mount --bind sram/busybox bin/busybox
# The shell's hottest code in SRAM: busybox-atrans-sram (atrans/busybox-atrans.sh)
# is busybox-atrans with an SRAM text, which the kernel runs from SRAM
# when it has the SRAM for it (/proc/sram: "text ok"; not with the HDMI
# display on); bound over busybox-atrans, every applet link runs it.
if [ -x usr/bin/busybox-atrans-sram ] && grep -q '^text ok' /proc/sram 2>/dev/null; then
  mark "sram busybox-atrans"
  mount --bind usr/bin/busybox-atrans-sram usr/bin/busybox-atrans
fi
# root's password, if setup has one: its hash, which the kernel offers to
# root alone (/proc/rp2350/root_hash, linux/mach-rp2350/board.c), goes in
# root's /etc/shadow entry, in the overlay. Without one the image's empty
# password stays. Every boot starts from setup's: a passwd lasts until
# reboot, as any change outside /home does.
h=
[ -e /proc/rp2350/root_hash ] && read -r h < /proc/rp2350/root_hash
if [ -n "$h" ]; then
  # Rewrite root's shadow hash without sed replacement metacharacter expansion,
  # keeping PID 1 on FDPIC $bb and without mutating IFS.
  {
    while IFS= read -r line || [ -n "$line" ]; do
      case "$line" in
        root:*) printf 'root:%s:%s\n' "$h" "${line#root:*:}" ;;
        *) printf '%s\n' "$line" ;;
      esac
    done < etc/shadow
  } > etc/shadow.new && $bb chmod 600 etc/shadow.new && $bb mv etc/shadow.new etc/shadow || $bb rm -f etc/shadow.new
fi
# /home: jffs2 on the flash region at 0x10100000 (the MTD device "home",
# rp2350-flash.c), kept across reboots; /root lives in it as /home/root.
# It is mounted only if it already holds jffs2 (an erase block that starts
# with a node's magic, 0x1985): this script never formats or erases it
# (setup's Initialize /home does, boot/src/flash.rs's format_home).
mark home
mtd home; home=$m
[ -n "$home" ] && home=/dev/$home
ok=0
if [ -n "$home" ] && [ -e "$home" ]; then
  printf '\205\031' > /overlay/magic
  i=0
  while [ $i -lt 64 ]; do
    dd if="$home" of=/overlay/block bs=2 count=1 skip=$((i * 8192)) 2>/dev/null
    grep -qF -f /overlay/magic /overlay/block && { ok=1; break; }
    i=$((i + 1))
  done
  rm -f /overlay/magic /overlay/block
  if [ $ok = 1 ]; then
    mount -t jffs2 -o noatime "${home#/dev/}" home || ok=0
  else
    echo "overlay-init: no jffs2 in the /home flash; not touching it (setup's Initialize /home makes one)"
  fi
fi
if [ $ok = 1 ]; then
  [ -d home/root ] || { mkdir -m 700 home/root && cp -a /root/. home/root/; }
  mount --bind home/root root
  # ash and hush save their history through <file>.<pid>.new: one killed
  # while writing it (a reboot, the OOM killer) leaves it behind. No shell
  # runs yet, so every one left is stale.
  rm -f home/root/.ash_history.*.new home/root/.hush_history.*.new
else
  echo "overlay-init: /home is in RAM"
fi
# Consoles 2-4 (Alt-F2..F4): when HDMI is active and vt-watch is absent
# (minimal builds without atrans-root), fall back to inittab vt-login lines.
if [ -e /dev/glass ] && [ ! -x usr/sbin/vt-watch ]; then
  for n in 2 3 4; do
    grep -q "^tty$n::" etc/inittab || echo "tty$n::askfirst:/sbin/vt-login" >> etc/inittab
  done
fi
# the boot got this far: the boot stub's count of boots that didn't back
# to 0, and its watchdog off (linux/mach-rp2350/board.c, boot/src/boot.rs)
echo ok > /proc/rp2350/boot_ok 2>/dev/null
mark "exec init"
umount /proc
mount --move /dev dev
pivot_root . rom
exec /bin/busybox chroot . /sbin/init
S
chmod 755 "$T/sbin/overlay-init"

# ---- network ------------------------------------------------------------------------
# eth0 is backed by core 1 (Wi-Fi when enabled, or composite USB CDC-ECM
# Ethernet in console mode when Wi-Fi is off/unconfigured). DHCP starts in the
# background at once so boot doesn't wait for a lease; if no DHCP server
# answers on a live link (e.g. direct USB Ethernet without Internet Sharing),
# 50-linklocal assigns an RFC 3927 169.254.x.y/16 address while udhcpc keeps
# retrying in the background. Without an MMU, udhcpc -b (which daemonizes by
# re-executing itself) dies: it runs with -f, backgrounded by the shell.
cat > "$T/etc/network/interfaces" <<'N'
auto lo
iface lo inet loopback

auto eth0
iface eth0 inet manual
  up ip link set eth0 up
  up udhcpc -f -R -t 3 -T 2 -A 15 -O ntpsrv -i eth0 -p /var/run/udhcpc.eth0.pid </dev/null >/dev/null 2>&1 &
  down kill $(cat /var/run/udhcpc.eth0.pid) 2>/dev/null; ip link set eth0 down
N
mkdir -p "$T/usr/share/udhcpc/default.script.d"
cat > "$T/usr/share/udhcpc/default.script.d/50-linklocal" <<'S'
#!/bin/sh
# RFC 3927 IPv4 link-local fallback (169.254.1.0 - 169.254.254.255) when DHCP
# gets no reply on USB CDC-ECM Ethernet (plugged directly into a host without
# Internet Sharing / DHCP). Restricted to USB transport so slow Wi-Fi DHCP
# never assigns a link-local address. udhcpc keeps retrying in the background
# and replaces this address if a DHCP lease later arrives.
[ "$1" = "leasefail" ] || exit 0
[ -n "${interface:-}" ] || exit 0
[ "$(cat "/sys/class/net/$interface/transport" 2>/dev/null)" = "usb" ] || exit 0
[ "$(cat "/sys/class/net/$interface/carrier" 2>/dev/null)" = "1" ] || exit 0
ip -4 addr show dev "$interface" 2>/dev/null | grep -q "inet " && exit 0
mac=$(cat "/sys/class/net/$interface/address" 2>/dev/null)
h1=${mac%:*}; h1=${h1##*:}
h2=${mac##*:}
case "$h1" in [0-9a-fA-F][0-9a-fA-F]) ;; *) h1=50 ;; esac
case "$h2" in [0-9a-fA-F][0-9a-fA-F]) ;; *) h2=02 ;; esac
a=$(( $(printf '%d' "0x$h1") % 254 + 1 ))
b=$(( $(printf '%d' "0x$h2") % 254 + 1 ))
i=0
while [ "$i" -lt 8 ]; do
  ip="169.254.$a.$b"
  if ! command -v arping >/dev/null 2>&1 || arping -D -q -c 2 -w 2 -I "$interface" "$ip"; then
    /sbin/ifconfig "$interface" "$ip" netmask 255.255.0.0 broadcast 169.254.255.255 up
    exit 0
  fi
  a=$(( (a + 37) % 254 + 1 ))
  b=$(( (b + 73) % 254 + 1 ))
  i=$((i + 1))
done
S
chmod 755 "$T/usr/share/udhcpc/default.script.d/50-linklocal"
# The lease's NTP servers (DHCP option 42, often the router) go to ntpsync
# (S43ntpsync), which is told to set the clock now: at boot, and again each
# time the lease is renewed, which includes the link coming back.
cat > "$T/usr/share/udhcpc/default.script.d/60-ntp" <<'S'
#!/bin/sh
case "$1" in
bound|renew)
  echo "${ntpsrv:-}" > /var/run/ntp.servers
  kill -HUP "$(cat /var/run/ntpsync.pid 2>/dev/null)" 2>/dev/null
  ;;
esac
exit 0
S
chmod 755 "$T/usr/share/udhcpc/default.script.d/60-ntp"
# When the link comes back after a loss (core 1 rejoined), ask udhcpc to
# renew at once: the lease may have changed, or the network may be another.
# watchd (S42watchd) runs "S41linkwatch event CARRIER" when it changes.
rm -f "$T/etc/init.d/S41linkwatch"
cat > "$T/etc/init.d/S41linkwatch" <<'S'
#!/bin/sh
case "$1" in
event)
  [ "$2" = 1 ] && kill -USR1 "$(cat /var/run/udhcpc.eth0.pid)" 2>/dev/null
  ;;
esac
exit 0
S
chmod 755 "$T/etc/init.d/S41linkwatch"
# One watcher for the SD card and the link (tests/watchd.c): it reads
# their sysfs files every 2 s and runs the scripts' "event" when one
# changes. (Shell loops cost a hush process each, about 130 KiB.)
cat > "$T/etc/init.d/S42watchd" <<'S'
#!/bin/sh
PID=/var/run/watchd.pid
case "$1" in
start)
  watchd 2 /sys/block/mmcblk0/size "/etc/init.d/S03sd event" \
    /sys/class/net/eth0/carrier "/etc/init.d/S41linkwatch event" </dev/null >/dev/null 2>&1 &
  echo $! > $PID
  ;;
stop)
  [ -f $PID ] && kill "$(cat $PID)" 2>/dev/null
  rm -f $PID
  ;;
esac
S
chmod 755 "$T/etc/init.d/S42watchd"
# The clock (tests/ntpsync.c): the board has no battery-backed clock and
# starts in 1970. ntpsync sets it from the lease's NTP servers, else
# pool.ntp.org, as soon as one answers, then every hour, and when 60-ntp
# says a lease came in.
cat > "$T/etc/init.d/S43ntpsync" <<'S'
#!/bin/sh
PID=/var/run/ntpsync.pid
case "$1" in
start)
  [ -x /usr/sbin/ntpsync ] || exit 0
  # ntpsync writes $PID itself, once a SIGHUP from 60-ntp can't kill it
  rm -f $PID
  ntpsync -p $PID </dev/null >/dev/null 2>&1 &
  ;;
stop)
  [ -f $PID ] && kill "$(cat $PID)" 2>/dev/null
  rm -f $PID
  ;;
restart)
  "$0" stop; "$0" start
  ;;
esac
S
chmod 755 "$T/etc/init.d/S43ntpsync"
# mDNS (tests/mdnsd.c): the board answers as HOSTNAME.local (rp2350.local)
# and its ssh and telnet show up in service browsers. It follows eth0's
# address and link itself, announcing again when either changes.
cat > "$T/etc/init.d/S45mdnsd" <<'S'
#!/bin/sh
PID=/var/run/mdnsd.pid
case "$1" in
start)
  [ -x /usr/sbin/mdnsd ] || exit 0
  s=_telnet._tcp:23
  [ -x /usr/sbin/dropbear ] && s="_ssh._tcp:22 $s"
  [ -x /usr/sbin/crystalx-web ] && s="$s _http._tcp:8080"
  mdnsd -i eth0 $s </dev/null >/dev/null 2>&1 &
  echo $! > $PID
  echo "mdnsd: $(hostname).local"
  ;;
stop)
  [ -f $PID ] && kill "$(cat $PID)" 2>/dev/null
  rm -f $PID
  ;;
restart)
  "$0" stop; sleep 1; "$0" start
  ;;
esac
S
chmod 755 "$T/etc/init.d/S45mdnsd"

# ---- SD card ------------------------------------------------------------------------
cat > "$T/etc/init.d/S03sd" <<'S'
#!/bin/sh
# The SD card (mmcblk0, rp2350-sd.c: core 1 runs the card and looks for one
# about once a second; the disk's size is 0 while there is none). A card
# that is in at boot is mounted at once; after that watchd (S42watchd) looks
# at its size every 2 s and runs "S03sd event SIZE" when it changes. When a
# card goes in, its
# partitions are read and the first partition, or the whole card if it has
# no partition table, is mounted as FAT at /mnt/sd. When it comes out,
# /mnt/sd is unmounted. A card unmounted by hand stays unmounted until it
# comes out. Linux's own swap needs an MMU; ATRANS swap (atrans-swapon,
# from post-build.sh) takes a swap partition, or else
# /mnt/sd/atrans.swp, and is turned off before the card is let go.
D=mmcblk0
is_swap() {
  [ "$(dd if="$1" bs=1 skip=4086 count=10 2>/dev/null)" = SWAPSPACE2 ]
}
mounted() {
  while read -r _ m _; do [ "$m" = /mnt/sd ] && return 0; done < /proc/mounts
  return 1
}
card_in() {
  partprobe /dev/$D
  for p in /sys/block/$D/$D*; do
    [ -e "$p" ] || continue
    is_swap "/dev/${p##*/}" && [ -x /usr/sbin/atrans-swapon ] && atrans-swapon "/dev/${p##*/}"
  done
  p=/dev/${D}p1
  [ -b "$p" ] || p=/dev/$D
  r=0
  is_swap "$p" || mount -t vfat -o noatime "$p" /mnt/sd || r=1
  # no swap partition: a swap file on the FAT (/mnt/sd/atrans.swp), if any
  [ -x /usr/sbin/atrans-swapon ] && atrans-swapon
  return $r
}
card_out() {
  # Swap off before the card is let go (the swap may be a file on the FAT).
  # "off" swaps every swapped-out process back in, and is refused (EBUSY)
  # if they don't fit; with the card gone (size 0) it kills them instead,
  # since their memory went with it. At shutdown, what doesn't fit is
  # killed ("off force"): init kills it next anyway.
  if [ -w /proc/atrans-swap ]; then
    echo off > /proc/atrans-swap 2>/dev/null ||
      { [ "$1" = stop ] && echo "off force" > /proc/atrans-swap 2>/dev/null; }
  fi
  mounted && umount -l /mnt/sd
  partprobe /dev/$D 2>/dev/null
}
size() {
  read -r size < /sys/block/$D/size
  echo "$size"
}
case "$1" in
start)
  [ -e /sys/block/$D ] || exit 0
  mkdir -p /mnt/sd
  [ "$(size)" != 0 ] && ! mounted && card_in && echo "SD card on /mnt/sd"
  ;;
event)
  if [ "$2" != 0 ]; then
    mounted || card_in
  else
    card_out
  fi
  ;;
stop)
  card_out stop
  ;;
restart)
  "$0" stop
  "$0" start
  ;;
esac
S
chmod 755 "$T/etc/init.d/S03sd"

# ---- services ---------------------------------------------------------------------
# Kernel memory outside the ATRANS pool can't move or be swapped: cap the
# TCP socket buffers (the kernel's defaults allow 128 KiB per socket here,
# twice that in skb overhead).
cat > "$T/etc/init.d/S02memlimits" <<'S'
#!/bin/sh
[ "$1" = start ] || exit 0
echo "4096 16384 65536" > /proc/sys/net/ipv4/tcp_rmem
echo "4096 16384 65536" > /proc/sys/net/ipv4/tcp_wmem
echo 65536 > /proc/sys/net/core/rmem_max
echo 65536 > /proc/sys/net/core/wmem_max
# when the OOM killer has to run after all (swap and the pool's lending
# came up short), it takes the process whose allocation failed, not one of
# the programs already running
echo 1 > /proc/sys/vm/oom_kill_allocating_task
exit 0
S
chmod 755 "$T/etc/init.d/S02memlimits"
# ...and never the daemons that let you back in. The ones that start
# sessions or jobs get -999: the kernel treats it as -1000 (never killed,
# not even as the allocating task: linux/apply.sh, mm/oom_kill.c) but resets
# it to 0 at exec (fs/exec.c), so the logins, ssh commands and cron jobs
# they start don't inherit it; -1000 would be inherited.
cat > "$T/etc/init.d/S99oomadj" <<'S'
#!/bin/sh
[ "$1" = start ] || exit 0
for d in watchd syslogd klogd udhcpc mdnsd ntpsync; do
  for p in $(pidof $d); do echo -1000 > /proc/$p/oom_score_adj; done
done
for d in dropbear crystalx-web telnetd crond inetd vt-watch getty; do
  for p in $(pidof $d); do echo -999 > /proc/$p/oom_score_adj; done
done
exit 0
S
chmod 755 "$T/etc/init.d/S99oomadj"
# Kernel stacks in SRAM (linux/drivers/rp2350/rp2350-sram.c): turn on before
# dropbear and crystalx-web start (after low-frequency watchd/mdnsd), moving
# 2 x 8 KiB active daemon stacks out of low PSRAM into idle SRAM while keeping
# 11 of the 13 slots free for shells, ssh sessions, tmux, and forked commands.
rm -f "$T/etc/init.d/S95sram" "$T/etc/init.d/S41sram"
cat > "$T/etc/init.d/S48sram" <<'S'
#!/bin/sh
[ "$1" = start ] || exit 0
[ -w /proc/sram ] && echo "stacks on" > /proc/sram
exit 0
S
chmod 755 "$T/etc/init.d/S48sram"
# no modules here
rm -f "$T/etc/init.d/S11modules"
# rcS: a marker per init script in the kernel log, timestamped there, so a
# slow boot shows which script took the time (dmesg | grep rcS:)
grep -q 'rcS: ' "$T/etc/init.d/rcS" ||
  sed -i 's|^\t\[ ! -f "\$i" \] && continue$|&\n\techo "rcS: $i" > /dev/kmsg 2>/dev/null|' "$T/etc/init.d/rcS"
# SSH & telnet: when ATRANS inetd is present, run dropbear (-i -R) and
# telnetd (-i) on demand via S47inetd (before S48sram so idle inetd does not
# occupy an SRAM kernel stack slot). Reclaims ~100-115 KiB of pinned low RAM
# (FDPIC telnetd) and ~372 KiB of high pool RAM (280 KiB pinned dropbear text
# + 92 KiB data) when no remote session is open. On minimal FDPIC-only builds
# without /usr/sbin/inetd, keep Buildroot's standalone S50telnet intact.
ln -sfn /home/dropbear "$T/etc/dropbear"
if [ -x "$T/usr/sbin/inetd" ] || [ -L "$T/usr/sbin/inetd" ]; then
  rm -f "$T/etc/init.d/S50dropbear" "$T/etc/init.d/S50telnet"
  : > "$T/etc/inetd.conf"
  if [ -x "$T/usr/sbin/dropbear" ] || [ -L "$T/usr/sbin/dropbear" ]; then
    echo "22 stream tcp nowait root /usr/sbin/dropbear dropbear -i -R" >> "$T/etc/inetd.conf"
  fi
  if [ -x "$T/usr/sbin/telnetd" ] || [ -L "$T/usr/sbin/telnetd" ]; then
    echo "23 stream tcp nowait root /usr/sbin/telnetd telnetd -i" >> "$T/etc/inetd.conf"
  fi
  cat > "$T/etc/init.d/S47inetd" <<'S'
#!/bin/sh
PID=/var/run/inetd.pid
CONF=/etc/inetd.conf
alive() {
  [ -f "$PID" ] || return 1
  p=$(cat "$PID" 2>/dev/null) || return 1
  [ -n "$p" ] && [ "$(cat "/proc/$p/comm" 2>/dev/null)" = inetd ] && kill -0 "$p" 2>/dev/null
}
case "$1" in
start)
  [ -x /usr/sbin/inetd ] && [ -s "$CONF" ] || exit 0
  alive && exit 0
  mkdir -p -m 700 /home/dropbear
  setsid /usr/sbin/inetd -f "$CONF" </dev/null >/dev/null 2>&1 &
  p=$!
  echo "$p" > "$PID"
  echo -999 > "/proc/$p/oom_score_adj" 2>/dev/null || true
  ports=""
  while read -r port _; do
    case "$port" in ''|'#'*) continue ;; esac
    ports="${ports:+$ports }$port"
  done < "$CONF"
  echo "inetd: listening ($ports)"
  ;;
stop)
  if alive; then
    kill "$p" 2>/dev/null
  fi
  rm -f "$PID"
  ;;
reload)
  if alive; then
    kill -HUP "$p" 2>/dev/null
  fi
  ;;
restart)
  "$0" stop; sleep 1; "$0" start
  ;;
esac
S
  chmod 755 "$T/etc/init.d/S47inetd"
fi

# Lazy HDMI consoles 2-4 (Alt-F2..F4): a single tiny ATRANS vt-watch daemon
# watches /sys/class/tty/tty0/active (POLLPRI, zero polling) and spawns
# glassterm + glass-login on ttyN only when the user actually switches to it.
# On headless boards (/dev/glass absent) this exits immediately with 0 cost.
cat > "$T/etc/init.d/S46vtwatch" <<'S'
#!/bin/sh
PID=/var/run/vt-watch.pid
alive() {
  [ -f "$PID" ] || return 1
  p=$(cat "$PID" 2>/dev/null) || return 1
  [ -n "$p" ] && [ "$(cat "/proc/$p/comm" 2>/dev/null)" = vt-watch ] && kill -0 "$p" 2>/dev/null
}
case "$1" in
start)
  [ -e /dev/glass ] && [ -x /usr/sbin/vt-watch ] || exit 0
  alive && exit 0
  setsid env -i PATH=/sbin:/usr/sbin:/bin:/usr/bin TERM=linux /usr/sbin/vt-watch 2 4 </dev/null >/dev/null 2>&1 &
  p=$!
  echo "$p" > "$PID"
  echo -999 > "/proc/$p/oom_score_adj" 2>/dev/null || true
  ;;
stop)
  if alive; then
    kill "$p" 2>/dev/null
  fi
  rm -f "$PID"
  ;;
restart)
  "$0" stop; sleep 1; "$0" start
  ;;
esac
S
chmod 755 "$T/etc/init.d/S46vtwatch"

# ---- terminals: color and mouse -------------------------------------------------
# Telnet logins arrive as vt102 and the console's getty would say vt100, so
# programs would draw without color. Every client this board meets (Terminal,
# iTerm, PuTTY, screen) is an xterm, so a login shell upgrades those names.
# Scripts (TERM=dumb or unset, not a login shell) are left alone.
mkdir -p "$T/etc/profile.d"
cat > "$T/etc/profile.d/term.sh" <<'S'
case "$TERM" in
  vt100|vt102|vt220|xterm) export TERM=xterm-256color ;;
  # "linux" is right on the HDMI display's console (console-getty)
  linux) [ /proc/self/fd/0 -ef /dev/console ] || export TERM=xterm-256color ;;
esac
# tmux treats a client as UTF-8 only if LC_ALL, LC_CTYPE or LANG says so;
# otherwise it draws every non-ASCII cell as '_' (rain's katakana, mc's and
# htop's box lines). Those clients all speak UTF-8.
[ -n "$LC_ALL$LC_CTYPE$LANG" ] || export LANG=C.UTF-8
S
# X on the HDMI display: a login in glassterm on console N gets DISPLAY=:N,
# glassterm's socket, which starts the console's X server for the first
# client (extras/glassterm). login clears the environment, so it is set
# here, from glassterm's /run/glassterm.N ("PID PTY on|off").
cat > "$T/etc/profile.d/glass-x.sh" <<'S'
if [ -z "$DISPLAY" ]; then
  _gx_tty=$(tty 2>/dev/null)
  for _gx_m in /run/glassterm.*; do
    _gx_n=${_gx_m##*.}
    case $_gx_n in ''|*[!0-9]*) continue ;; esac
    read -r _gx_pid _gx_pty _gx_on < "$_gx_m" 2>/dev/null || continue
    if [ "$_gx_pty" = "$_gx_tty" ] && [ -S "/tmp/.X11-unix/X$_gx_n" ]; then
      export DISPLAY=":$_gx_n"
      break
    fi
  done
  unset _gx_tty _gx_m _gx_n _gx_pid _gx_pty _gx_on
fi
S
# The console's getty (Buildroot's inittab line for "console") with the
# terminal type of what /dev/console is: the HDMI display (the kernel's
# last console= is tty0 when the USB port takes keyboards, boot/src/fdt.rs)
# is a Linux VT, "linux"; the USB console is an xterm.
# On the HDMI display the login runs in glassterm (extras/glassterm: 256
# colours), on console 1, in place of this script (no shell left waiting).
# If it can't start it leaves /run/glassterm.failed, and init's next run of
# this script is the plain getty.
# glass-login is login's prompt without login's 60-second timeout: when it
# ran out, glassterm ended and init started it again, a new process every
# minute on each console nobody had logged in on, and console 1's switched
# the display back to it each time. Use the cross-compiled ATRANS C binary
# (/usr/sbin/glass-login, 16 KiB stack in high pool) when available, with a
# hush fallback for minimal builds without atrans-root.
if [ -x "$T/usr/sbin/glass-login" ]; then
  ln -sfn /usr/sbin/glass-login "$T/sbin/glass-login"
else
  rm -f "$T/sbin/glass-login"
  cat > "$T/sbin/glass-login" <<'S'
#!/bin/hush
cat /etc/issue 2>/dev/null
read -r host < /proc/sys/kernel/hostname
while :; do
  printf '%s login: ' "$host"
  read -r user || exit 1
  case "$user" in
    ''|-*) continue ;;
  esac
  exec /bin/login -- "$user"
done
S
  chmod 755 "$T/sbin/glass-login"
fi
cat > "$T/sbin/console-getty" <<'S'
#!/bin/sh
t=xterm-256color
read -r cmdline < /proc/cmdline
for a in $cmdline; do
  case "$a" in
    console=tty0|console=tty[1-9]*) t=linux ;;
    console=*) t=xterm-256color ;;
  esac
done
if [ $t = linux ] && [ -e /dev/glass ] && [ -x /usr/bin/glassterm ] && [ ! -e /run/glassterm.failed ]; then
  exec /usr/bin/glassterm -c 1 -F /run/glassterm.failed -e /sbin/glass-login
fi
exec /sbin/getty -L console 0 "$t"
S
chmod 755 "$T/sbin/console-getty"
sed -i 's|^console::respawn:/sbin/getty .*|console::respawn:/sbin/console-getty|' "$T/etc/inittab"
# The hostname is the system name from setup, which the stub gives the
# kernel (hostname= in bootargs); /etc/hostname (rp2350) only when the
# kernel has none ("(none)": a stub from before the name)
sed -i 's|^::sysinit:/bin/hostname -F /etc/hostname$|::sysinit:/bin/sh -c '"'"'read -r h < /proc/sys/kernel/hostname; [ "$h" != "(none)" ] \|\| hostname -F /etc/hostname'"'"'|' "$T/etc/inittab"
grep -q '^::sysinit:/bin/sh -c .*hostname -F /etc/hostname' "$T/etc/inittab" || { echo "post-build: inittab's hostname line changed" >&2; exit 1; }
# Consoles 2-4 (Alt-F2..F4): a login each, in glassterm when it can start,
# else the plain one. Added to /etc/inittab at boot by overlay-init only when
# /dev/glass exists (headless boards don't spawn three idle hush shells).
cat > "$T/sbin/vt-login" <<'S'
#!/bin/sh
if [ -e /dev/glass ] && [ -x /usr/bin/glassterm ] && [ ! -e /run/glassterm.failed ]; then
  exec /usr/bin/glassterm -F /run/glassterm.failed -e /sbin/glass-login
fi
exec /sbin/glass-login
S
chmod 755 "$T/sbin/vt-login"
sed -i '/^tty[234]::askfirst:\/sbin\/vt-login$/d' "$T/etc/inittab"
# The HDMI display's font (docs/display.md): glassfont shows the font and
# the ones the kernel has, glassfont NAME sets it now and for every boot
# after (/home/glassfont, set again by S01glass before the getty).
cat > "$T/usr/bin/glassfont" <<'S'
#!/bin/sh
# glassfont [NAME]: the HDMI console's font: with no NAME, the font now
# and the compiled-in ones it can be; with one, that font from now on
# (kept in /home/glassfont for the next boots). setfont loads others, for
# this boot only.
p=/sys/module/rp2350_glass/parameters
# the display node's driver is bound only when core 1 runs the display
if [ ! -r $p/font ] || [ ! -e /sys/bus/platform/devices/2003d000.display/driver ]; then
  echo "glassfont: the HDMI display is off (setup: Display)" >&2
  exit 1
fi
if [ $# -eq 0 ]; then
  read -r f < $p/font
  read -r all < $p/fonts
  echo "font: $f"
  echo "fonts: $all"
  exit 0
fi
echo "$1" > $p/font || { echo "glassfont: no font $1 (glassfont lists them)" >&2; exit 1; }
if [ -d /home ] && echo "$1" > /home/glassfont.new; then
  mv /home/glassfont.new /home/glassfont
fi
S
chmod 755 "$T/usr/bin/glassfont"
# The display's mode: glassmode lists the modes, glassmode MODE changes it
# (or turns the display off), kept if Enter comes within 15 s and then for
# the next boots (/home/glassmode, "setup's mode, the mode", while setup's
# Display stays the same).
cat > "$T/usr/bin/glassmode" <<'S'
#!/bin/sh
# glassmode [-y] [-f] [MODE]: the HDMI display's mode. With no MODE, the
# mode now, setup's and the ones there are. MODE: a number from the list,
# a size (1280x720), a size and refresh (1280x720@30), or off. A new mode
# goes back to the old one unless Enter comes within 15 s (-y: kept at
# once); kept, it is the mode at boot too, until setup's Display changes.
# off: with the USB port taking keyboards the display is the only console
# there, so only with -f.
p=/sys/module/rp2350_glass/parameters
if [ ! -r $p/mode ] || [ ! -e /sys/bus/platform/devices/2003d000.display/driver ]; then
  echo "glassmode: no display this boot: turn it on in setup (reboot config), Display" >&2
  exit 1
fi
name() {
  [ "$1" = 0 ] && { echo off; return; }
  while read -r n s r; do
    [ "$n" = "$1" ] && { echo "$s at $r Hz"; return; }
  done < $p/modes
}
yes= force= want=
for a; do
  case "$a" in
    -y) yes=1 ;;
    -f) force=1 ;;
    -*) echo "usage: glassmode [-y] [-f] [MODE | off]" >&2; exit 2 ;;
    *) want=$a ;;
  esac
done
read -r cur < $p/mode
read -r boot < $p/boot_mode
if [ -z "$want" ]; then
  echo "mode: $(name $cur)"
  echo "setup's: $(name $boot)"
  while read -r n s r; do echo "  $n  $s at $r Hz"; done < $p/modes
  echo "  off"
  exit 0
fi
n=
case "$want" in
  off) n=0 ;;
  *x*)
    size=${want%@*} hz=
    [ "$size" = "$want" ] || hz=${want#*@}
    hz=${hz%Hz}
    while read -r m s r; do
      if [ "$s" = "$size" ] && { [ -z "$hz" ] || [ "$r" = "$hz" ]; }; then n=$m; break; fi
    done < $p/modes ;;
  *[!0-9]*) ;;
  *) [ -n "$(name $want)" ] && n=$want ;;
esac
[ -n "$n" ] || { echo "glassmode: no mode $want (glassmode lists them)" >&2; exit 1; }
if [ "$n" = 0 ] && [ -z "$force" ] && [ -e /sys/bus/platform/devices/20068140.keyboard/driver ]; then
  echo "glassmode: the USB port takes keyboards: off leaves no console there (-f to do it anyway)" >&2
  exit 1
fi
keep() {
  if [ "$1" = "$boot" ]; then
    rm -f /home/glassmode
  elif [ -d /home ] && echo "$boot $1" > /home/glassmode.new; then
    mv /home/glassmode.new /home/glassmode
  fi
}
if [ "$n" = "$cur" ]; then keep "$n"; exit 0; fi
echo "$n" > $p/mode || { echo "glassmode: core 1 couldn't run $(name $n)" >&2; exit 1; }
if [ -n "$yes" ] || [ "$n" = 0 ]; then keep "$n"; exit 0; fi
back() {
  echo "$cur" > $p/mode
  echo "glassmode: back to $(name $cur)" >&2
  exit 1
}
trap back HUP INT TERM
msg="glassmode: $(name $n): Enter within 15 s keeps it"
echo "$msg"
case "$(tty)" in
  /dev/tty[0-9]*) ;;
  *) [ "$cur" = 0 ] || printf '\n%s (on the terminal that ran glassmode)\n' "$msg" > /dev/tty0 2>/dev/null ;;
esac
read -t 15 _ || back
trap - HUP INT TERM
keep "$n"
S
chmod 755 "$T/usr/bin/glassmode"
# At boot, before the getty: the mode glassmode kept (if setup's is still
# the one it was kept with), then the font glassfont kept.
rm -f "$T/etc/init.d/S01glassfont"
cat > "$T/etc/init.d/S01glass" <<'S'
#!/bin/sh
[ "$1" = start ] || exit 0
p=/sys/module/rp2350_glass/parameters
[ -w $p/mode ] && [ -e /sys/bus/platform/devices/2003d000.display/driver ] || exit 0
if [ -r /home/glassmode ] && read -r b m < /home/glassmode; then
  read -r boot < $p/boot_mode
  if [ "$b" = "$boot" ]; then
    echo "$m" > $p/mode 2>/dev/null || echo "glassmode: no mode $m any more" >&2
  fi
fi
if [ -r /home/glassfont ]; then
  read -r f < /home/glassfont
  echo "$f" > $p/font 2>/dev/null || echo "glassfont: no font $f any more" >&2
fi
exit 0
S
chmod 755 "$T/etc/init.d/S01glass"
cat > "$T/etc/profile.d/oomadj.sh" <<'S'
echo 0 > /proc/$$/oom_score_adj 2>/dev/null
S
# tmux: 256 colors and true color inside, the mouse on (select a pane or
# window, scroll, resize), and a shorter history: scrollback is RAM.
cat > "$T/etc/tmux.conf" <<'S'
set -g default-terminal "tmux-256color"
set -as terminal-features ",xterm-256color:RGB"
set -g mouse on
set -g history-limit 1000
S

# ---- the xip romfs: text that runs in place from flash ------------------------------
# The files in xiprom.list go into out/xip.romfs too (mkxiprom.py), which
# load.sh writes to flash at 0x10200000 (at most 0x1F8000 bytes);
# overlay-init binds them over their copies here when its stamp matches.
python3 /native/mkxiprom.py "$T" /out/xip.romfs /native/xiprom.list 0x1F8000
