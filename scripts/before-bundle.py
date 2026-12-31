#!/usr/bin/env python3
"""Runs right before `tauri build` bundles the app (beforeBundleCommand in tauri.release.conf.json).

macOS: signs the programs in the app's resources (scripts/sign-mac.sh). Elsewhere: nothing to do.
"""
import subprocess
import sys
from pathlib import Path

if sys.platform == "darwin":
    sys.exit(subprocess.run([str(Path(__file__).resolve().parent / "sign-mac.sh")]).returncode)
