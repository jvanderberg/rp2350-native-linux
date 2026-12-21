# SPDX-License-Identifier: MIT
"""Write the extras ZIP from the build's staging directory."""
import hashlib
from pathlib import Path
import re
import sys
import zipfile

# These upstream inputs are checked by Buildroot and the emulator build scripts.
SOURCES = {
    'mac/source/umac.tar.gz', 'mac/source/musashi.tar.gz',
    'consoles/source/nes.tar.gz', 'consoles/source/snes.tar.gz',
    'zip/source/zip/zip30.tar.gz', 'zip/source/unzip/unzip_6.0.orig.tar.gz',
}
PRIVATE = re.compile(
    r'(^|/)roms/|\.(nes|sfc|smc|rom|swc|fig|unf|unif|fds|srm|sav|wad|wl1|bin|dsk|img|image|dc42|hfv)(\.|$)'
    r'|\.(zip|7z|rar|tar|tgz|gz|xz|bz2|zst)$', re.I)
EMPTY_BANK = b'GLASS-HIROM-BANKS-v1'.ljust(0x100000, b'\0')
# Only the original demo built from consoles/coral-rush may ship as a cartridge.
DEMO = 'consoles/CoralRush.sfc'
DEMO_SHA256 = 'f09f90bf3c6cd96a7426dd7ebf4d33ce3f07f1f0624be3a719ad51d6b0e3f209'


def package(out):
    out.parent.mkdir(parents=True, exist_ok=True)
    temp = out.with_name(out.name + '.new')
    try:
        with zipfile.ZipFile(temp, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            for path in sorted(Path('.').rglob('*')):
                name = path.as_posix()
                if path.is_symlink():
                    raise ValueError(f'unexpected symlink in extras: {name}')
                if not path.is_file():
                    continue
                if name != DEMO and name not in SOURCES and PRIVATE.search(name):
                    raise ValueError(f'private game data or unexpected archive: {name}')
                data = path.read_bytes()
                if name == DEMO and hashlib.sha256(data).hexdigest() != DEMO_SHA256:
                    raise ValueError('unexpected Coral Rush cartridge')
                if data.startswith((b'NES\x1a', b'UNIF', b'FDS\x1a')):
                    raise ValueError(f'cartridge signature in {name}')
                if name == 'consoles/snes-4m' and data.count(EMPTY_BANK) != 1:
                    raise ValueError('expected an empty snes-4m streaming template')
                info = zipfile.ZipInfo.from_file(path, 'extras/' + name)
                z.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
            if 'extras/consoles/snes-4m' not in z.namelist():
                raise ValueError('missing snes-4m streaming template')
            if 'extras/' + DEMO not in z.namelist():
                raise ValueError('missing Coral Rush demo')
        temp.replace(out)
    finally:
        temp.unlink(missing_ok=True)
    print('extras-gcc:', out, out.stat().st_size, 'bytes')


if __name__ == '__main__':
    package(Path(sys.argv[1]))
