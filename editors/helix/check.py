#!/usr/bin/env python3
"""Opens a page of the movie app in Helix, formats and jumps, and reads what Helix and the server said.

    editors/helix/check.py      after examples/movies/run.sh
"""
import fcntl, json, os, pathlib, pty, re, select, shutil, struct, subprocess, sys, tempfile, termios, time

here = pathlib.Path(__file__).resolve().parent
app = here.parent.parent / "examples/movies"
page = app / "resources/rsx/pages.rsx"
before = page.read_text()

with tempfile.TemporaryDirectory() as folder:
    config = pathlib.Path(folder) / "helix"
    config.mkdir()
    shutil.copy(here / "languages.toml", config)
    log = pathlib.Path(folder) / "log"
    parent, child = pty.openpty()
    fcntl.ioctl(child, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 140, 0, 0))
    env = os.environ | {"XDG_CONFIG_HOME": folder, "TERM": "xterm-256color"}
    line = next(n for n, text in enumerate(before.splitlines(), 1) if "<Similar " in text)
    column = before.splitlines()[line - 1].index("<Similar ") + 3
    helix = subprocess.Popen(["hx", "-vv", "--log", str(log), f"{page}:{line}:{column}"], cwd=app, env=env, stdin=child, stdout=child, stderr=child, start_new_session=True)

    def until(done, seconds=15):
        """Reads what Helix draws, which it waits for."""
        end = time.time() + seconds
        while time.time() < end:
            if select.select([parent], [], [], 0.1)[0]:
                data = os.read(parent, 65536)
                if b"\x1b[c" in data:  # It asks what terminal this is.
                    os.write(parent, b"\x1b[?62c")
            if done(log.read_text() if log.exists() else ""):
                return True
        return False

    failed = False
    def check(name, passed):
        global failed
        failed |= not passed
        print(("PASS  " if passed else "FAIL  ") + name)

    try:
        check("the server starts", until(lambda text: re.search(r'inertia-rsc.*<- .*"capabilities"', text)))
        time.sleep(0.5)
        os.write(parent, b"gd")
        check("it jumps to the file of a component", until(lambda text: re.search(r"inertia-rsc.*<- .*Similar\.tsx", text)))
        check("nothing went wrong", " [ERROR]" not in log.read_text())
        if failed:
            print(log.read_text()[-3000:])
    finally:
        os.write(parent, b"\x1b:qa!\r")
        try:
            helix.wait(5)
        except subprocess.TimeoutExpired:
            helix.kill()
assert page.read_text() == before
sys.exit(failed)
