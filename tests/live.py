"""Decode images with libglycin and inspect the loader processes while they are alive.

usage: live.py LOADER_DIR IMAGE...
"""
import os
import re
import subprocess
import sys

import gi

gi.require_version("Gly", "2")
from gi.repository import Gio, GLib, Gly  # noqa: E402

# As named by procstat(1); None accepts any value except infinity
LIMITS = {"coredumpsize": "0", "filesize": "0", "maxprocesses": "1", "sbsize": "0", "openfiles": "4096", "vmemoryuse": None}


def procstat(*args):
    return subprocess.run(["/usr/bin/procstat", *args], capture_output=True, text=True, check=True).stdout


def loaders():
    out = subprocess.run(["/usr/bin/pgrep", "-P", str(os.getpid())], capture_output=True, text=True).stdout
    found = {}
    for pid in out.split():
        path = procstat("-h", "-b", pid).split(None, 3)[-1].strip()
        if "glycin-loaders" in path:
            found[pid] = path
    return found


def inspect(pid, path, loader_dir):
    """Return the problems of one loader process"""
    problems = []
    if not path.startswith(loader_dir):
        problems.append(f"wrong binary {path}")
    # Columns: PID COMM EUID RUID SVUID EGID RGID SVGID UMASK FLAGS GROUPS
    if "C" not in procstat("-h", "-s", pid).split()[9]:
        problems.append("not in capability mode")
    # Columns: PID COMM LIMIT SOFT [UNIT] HARD [UNIT]
    limits = {x[2]: x[3:] for x in map(str.split, procstat("-h", "-l", pid).splitlines())}
    for name, expected in LIMITS.items():
        values = [x for x in limits.get(name, ["infinity"]) if not x.isalpha() or x == "infinity"]
        if "infinity" in values or (expected is not None and set(values) != {expected}):
            problems.append(f"{name} is {values}")
    return problems


def main(loader_dir, images):
    failed = 0
    for image in images:
        name = os.path.basename(image)
        try:
            loaded = Gly.Loader.new(Gio.File.new_for_path(image)).load()
            frame = loaded.next_frame()
        except GLib.Error as err:
            print(f"FAILED  {name}: {err.message[:300]}")
            failed += 1
            continue
        procs = loaders()
        problems = [] if procs else ["no loader process, decoded inside of the application"]
        for pid, path in procs.items():
            problems += inspect(pid, path, loader_dir)
        used = ", ".join(sorted({os.path.basename(x) for x in procs.values()}))
        size = f"{frame.get_width()}x{frame.get_height()}"
        print(("FAILED  " if problems else "ok      ") + f"{name}: {size} {used} {'; '.join(problems)}")
        failed += bool(problems)
        del frame, loaded
    print(f"live: {failed} of {len(images)} failed")
    return bool(failed)


sys.exit(main(sys.argv[1], sys.argv[2:]))
