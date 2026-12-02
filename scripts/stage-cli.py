#!/usr/bin/env python3
"""Builds the `muesli` command and stages it for the app bundle: apps/desktop/resources/cli/.

    python3 scripts/stage-cli.py [target-triple]

The target comes from the argument, else TAURI_ENV_TARGET_TRIPLE (set by `tauri build` for
`beforeBuildCommand`), else the host's. The app's own executable is called muesli too, so the
command sits in its own folder inside the app (resources/cli/muesli, muesli.exe on Windows).
"""
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parent.parent
target = sys.argv[1] if len(sys.argv) > 1 else os.environ.get("TAURI_ENV_TARGET_TRIPLE", "")
command = ["cargo", "build", "--release", "-p", "muesli-cli", "--message-format=json-render-diagnostics"]
if target:
    command += ["--target", target]
built = subprocess.run(command, cwd=root, check=True, stdout=subprocess.PIPE, text=True).stdout
executable = None
for line in built.splitlines():
    try:
        message = json.loads(line)
    except ValueError:
        continue
    if message.get("reason") == "compiler-artifact" and message.get("executable") and message["target"]["name"] == "muesli":
        executable = Path(message["executable"])
if executable is None:
    sys.exit("cargo built no muesli executable")
folder = root / "apps" / "desktop" / "resources" / "cli"
shutil.rmtree(folder, ignore_errors=True)
folder.mkdir(parents=True)
shutil.copy2(executable, folder / executable.name)
print(f"staged {folder / executable.name}")
