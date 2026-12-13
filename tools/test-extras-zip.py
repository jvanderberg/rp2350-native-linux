# SPDX-License-Identifier: MIT
"""Run the release ZIP writer on harmless markers, never on cartridges."""
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

writer = Path(__file__).resolve().with_name('extras-zip.py')


def check(stage, out, expected_error=None):
    result = subprocess.run([sys.executable, writer, out], cwd=stage,
                            capture_output=True, text=True)
    if expected_error is None:
        result.check_returncode()
    elif not result.returncode or expected_error not in result.stderr:
        raise AssertionError(result.stderr or 'expected package rejection')


with tempfile.TemporaryDirectory() as temp:
    out = Path(temp) / 'test.zip'
    stage = Path(temp) / 'extras'
    (stage / 'consoles').mkdir(parents=True)
    template = stage / 'consoles/snes-4m'
    template.write_bytes(b'GLASS-HIROM-BANKS-v1'.ljust(0x100000, b'\0'))
    check(stage, out)
    original = out.read_bytes()
    with zipfile.ZipFile(out) as z:
        assert z.namelist() == ['extras/consoles/snes-4m']
    for name in ('local/target/backup.tar.xz', 'local/test.rom.gz', 'ROmS/unknown',
                 'test.nEs', 'sample.SfC', 'file.SmC', 'save.srm.new', 'games.7z'):
        path = stage / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b'marker')
        check(stage, out, 'private game data')
        path.unlink()
    template.write_bytes(b'not an empty bank')
    check(stage, out, 'empty snes-4m')
    assert out.read_bytes() == original
    assert not out.with_suffix('.zip.new').exists()
