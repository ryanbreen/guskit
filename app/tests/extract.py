"""Take a piece out of a source file, and run it on this host with stand-ins around it.

The pieces come from Gus Kit's program and from the Breenix that it is checked out in, as `build/guskit`."""
from pathlib import Path
import subprocess
import sys
import tempfile

APP = Path(__file__).resolve().parents[1] / 'src'
GUSKIT = APP.parents[1]
BREENIX = GUSKIT.parents[1]
if not (BREENIX / 'libs/libbreenix').is_dir():
    raise SystemExit("run these tests from a Breenix checkout that has this one: scripts/lanes.py guskit")


def item(source, marker):
    """The item that starts with `marker`, to the brace that closes it."""
    start = source.index(marker)
    end = source.index('{', start) + 1
    depth = 1
    while depth:
        depth += (source[end] == '{') - (source[end] == '}')
        end += 1
    return source[start:end]


def run_rust(test, code):
    """Run the tests in `code` with nothing but std."""
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory)
        (path / 'check.rs').write_text(code)
        command = ['rustc', '--edition=2021', '--test', '-Dwarnings', str(path / 'check.rs'), '-o', str(path / 'check')]
        if sys.platform == 'darwin':
            command = ['taskpolicy', '-b', *command]
        for step in command, [str(path / 'check')]:
            result = subprocess.run(step, capture_output=True, text=True)
            test.assertEqual(result.returncode, 0, result.stdout + result.stderr)
