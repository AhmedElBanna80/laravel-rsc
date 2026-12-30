#!/usr/bin/env python3
"""Opens a page of the movie app in Zed, with this extension and a data folder of its own.

    npm run try      after examples/movies/run.sh, on a Mac with Zed

Zed starts the server only for a language that it has loaded: the grammar and all the queries.
"""
import json, os, pathlib, re, shutil, subprocess, sys, tempfile, time

here = pathlib.Path(__file__).resolve().parent.parent
app = here.parent.parent / "examples/movies"
target = here.parent.parent / "target"
binary = "/Applications/Zed.app/Contents/MacOS/zed"
log = pathlib.Path.home() / "Library/Logs/Zed/Zed.log"

if subprocess.run(["pgrep", "-f", binary], capture_output=True).stdout:
    sys.exit("Close Zed first: both write in the same log.")
env = os.environ | {"CARGO_TARGET_DIR": str(target)}
subprocess.run(["cargo", "build", "--quiet", "--release", "--target", "wasm32-wasip2"], cwd=here, env=env, check=True)


def opened(folder, change=lambda extension: None, then=lambda until, builds: None):
    """What Zed logs when it opens a page."""
    data = pathlib.Path(folder)
    extension = data / "extensions/installed/inertia-rsc"
    (extension / "grammars").mkdir(parents=True)
    (data / "config").mkdir()
    subprocess.run([here / "node_modules/.bin/tree-sitter", "build", "--wasm", "-o", extension / "grammars/rsx.wasm"], cwd=here / "grammar", check=True, capture_output=True)
    shutil.copytree(here / "languages", extension / "languages")
    shutil.copy(target / "wasm32-wasip2/release/inertia_rsc_zed.wasm", extension / "extension.wasm")
    # As Zed writes it when it builds an extension.
    manifest = (here / "extension.toml").read_text().replace("schema_version = 1\n", 'schema_version = 1\nlanguages = ["languages/rsx"]\n')
    (extension / "extension.toml").write_text(manifest + '\n[lib]\nkind = "Rust"\nversion = "0.7.0"\n')
    builds = data / "builds"
    builds.touch()
    build = data / "build.sh"
    build.write_text(f'printf . >> "{builds}"\nexec cargo build "$@"\n')
    own = {"initialization_options": {"build": f"sh {build}", "rustAnalyzer": False}}
    settings = {"lsp": {"inertia-rsc": own}, "auto_update": False, "telemetry": {"metrics": False, "diagnostics": False}, "auto_install_extensions": {"html": False}, "session": {"trust_all_worktrees": True}, "disable_ai": True}
    (data / "config/settings.json").write_text(json.dumps(settings))
    change(extension)
    start = log.stat().st_size if log.exists() else 0
    zed = subprocess.Popen([binary, "--user-data-dir", folder, app, app / "resources/rsx/pages.rsx"], env=os.environ | {"RUST_LOG": "info,lsp=trace"}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        def said():
            text = log.read_bytes() if log.exists() else b""
            return (text[start:] if len(text) >= start else text).decode(errors="replace")

        def until(pattern, times=1, seconds=30):
            end = time.time() + seconds
            while time.time() < end:
                if len(re.findall(pattern, said())) >= times:
                    return True
                time.sleep(0.3)
            return False

        until(r'didOpen.*"languageId":"rsx"|[Ff]ailed to (load|start) language')
        then(until, builds)
        return said()
    finally:
        zed.terminate()
        zed.wait(10)


failed = False
def check(name, passed, text=""):
    global failed
    failed |= not passed
    print(("PASS  " if passed else "FAIL  ") + name)
    if not passed:
        print(text[-2000:])

def spoil(extension):
    (extension / "languages/rsx/highlights.scm").write_text("(no_such_node) @tag\n")

def use(until, builds):
    """The server builds the app for its errors, with the command of the settings."""
    def built(times):
        end = time.time() + 30
        while time.time() < end and len(builds.read_text()) < times:
            time.sleep(0.3)
        return len(builds.read_text()) >= times

    check("Zed will tell the server of files that change", until(r'"id":"files","result":null'))
    check("the server builds the app, with the command of the settings", built(1))
    time.sleep(3)
    before = len(builds.read_text())
    source = app / "src/main.rs"
    source.write_text(source.read_text())
    check("and again after a change in a .rs file", built(before + 1))
    time.sleep(3)
    check("once", len(builds.read_text()) == before + 1)

with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
    text = opened(folder, then=use)
    check("Zed loads the language, and the server of the app opens the page", re.search(r'didOpen.*"languageId":"rsx"', text) and not re.search(r"ERROR.*(rsx|inertia-rsc|RSX)", text), text)
with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
    text = opened(folder, spoil)
    check("and not when a query is wrong", "didOpen" not in text and "no_such_node" in text, text)
sys.exit(failed)
