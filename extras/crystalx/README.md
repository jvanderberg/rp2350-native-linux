# crystalx - crystalX X11 server and terminal in browser tabs

The board image builds `crystalx-web` into `/usr/sbin/crystalx-web`, bundles
the WebAssembly client (`index.html`, `app.js`, `crystalx.wasm.gz`, built from
the `crystalx/` submodule) in `/usr/share/crystalx/`, and starts it at boot via
`/etc/init.d/S55crystalx` on port `8080`.

Open `http://BOARD.local:8080/` in a browser on another machine. Each browser
tab runs a full-viewport terminal with its own PTY, `/tmp/.X11-unix/X<N>`
socket, `DISPLAY=:N`, and `XAUTHORITY` cookie (including explicit `:10`..`:99`
entries for `../lib/x11.h`). Open another browser tab for another shell; X11
programs (`xmaze`, `xpulse`, `xmc`, `xeyes`, `xterm`, `xedit`, `mmbasic`) open
in their own browser tab (or show a one-click banner offering "Open in tab" /
"Show here" if popups are blocked), with no `DISPLAY`, `xhost`, X11 server, or
SSH client setup needed.

Control the service on the board:

    /etc/init.d/S55crystalx stop
    /etc/init.d/S55crystalx start
    /etc/init.d/S55crystalx restart

Or rebuild and run `crystalx-web` manually on the board:

    ./build.sh
    ./crystalx-web [-p PORT] [-b ADDR] [-d DIR] [-s SHELL] [-A]

Defaults: port `8080`, bind `0.0.0.0`, asset directory `.`, binary's directory,
or `/usr/share/crystalx`, shell `$SHELL` or `/bin/sh`.

- Authenticates against root's `/etc/shadow` password when set (HTTP Basic Auth
  mints an `HttpOnly; SameSite=Strict` session cookie for assets and `/ws`;
  passwordless boards allow access directly, matching console and telnet; pass
  `-A` to disable).
- Single process, single `poll()` loop, no threads and no external libraries.
- Serves `crystalx.wasm.gz` with `Content-Encoding: gzip` when the browser
  sends `Accept-Encoding: gzip` (~730 KiB, including the DejaVu font family).
