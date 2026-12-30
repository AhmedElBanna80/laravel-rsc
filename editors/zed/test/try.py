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


def opened(folder, change=lambda extension: None):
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
    settings = {"auto_update": False, "telemetry": {"metrics": False, "diagnostics": False}, "auto_install_extensions": {"html": False}, "session": {"trust_all_worktrees": True}, "disable_ai": True}
    (data / "config/settings.json").write_text(json.dumps(settings))
    change(extension)
    start = log.stat().st_size if log.exists() else 0
    zed = subprocess.Popen([binary, "--user-data-dir", folder, app, app / "resources/rsx/pages.rsx"], env=os.environ | {"RUST_LOG": "info,lsp=trace"}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(60):
            time.sleep(0.5)
            text = log.read_text(errors="replace")
            text = text[start:] if len(text) >= start else text
            if re.search(r'didOpen.*"languageId":"rsx"|[Ff]ailed to (load|start) language', text):
                break
        return text
    finally:
        zed.terminate()
        zed.wait(10)


failed = False
def check(name, passed, text):
    global failed
    failed |= not passed
    print(("PASS  " if passed else "FAIL  ") + name)
    if not passed:
        print(text[-2000:])

def spoil(extension):
    (extension / "languages/rsx/highlights.scm").write_text("(no_such_node) @tag\n")

with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
    text = opened(folder)
    check("Zed loads the language, and the server of the app opens the page", re.search(r'didOpen.*"languageId":"rsx"', text) and not re.search(r"ERROR.*(rsx|inertia-rsc|RSX)", text), text)
with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
    text = opened(folder, spoil)
    check("and not when a query is wrong", "didOpen" not in text and "no_such_node" in text, text)
sys.exit(failed)
