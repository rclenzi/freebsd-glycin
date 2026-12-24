"""Run the escape probe as a loader of the real libglycin and check every attempt."""
import os
import re
import sys

import gi

gi.require_version("Gly", "2")
from gi.repository import Gio, GLib, Gly  # noqa: E402

ECAPMODE, ENOTCAPABLE, ENOBUFS, EAGAIN, EPERM, EACCES, ENOMEM, ENOTSUP = 94, 93, 55, 35, 1, 13, 12, 45
CAP = {ECAPMODE, ENOTCAPABLE}
DENIED = {
    "open_read": CAP, "open_create": CAP, "open_relative": CAP, "stat": CAP, "unlink": CAP,
    "shm_named": CAP, "connect_inet": CAP | {ENOBUFS},
    "connect_unix": CAP | {ENOBUFS}, "listen_inet": CAP | {ENOBUFS}, "signal_host": {EPERM}, "fork": {EAGAIN},
    "kill_host": CAP, "read_host_arguments": CAP | {EPERM}, "ptrace_host": CAP, "ioctl_dbus": CAP, "map_wx": {EACCES, ENOTSUP, EPERM},
    "write_then_exec": {EACCES}, "raise_limit": {EPERM}, "exhaust_memory": {ENOMEM}, "exec": CAP,
}
ALLOWED = {"ok_memfd", "ok_kqueue", "ok_thread"}
# Without sandbox these have to work, or the probe would prove nothing. Not part
# of it is signal_host: the host starts every loader in a session of its own.
CONTROL = {"open_read", "open_create", "open_relative", "stat", "unlink", "shm_named",
           "connect_inet", "listen_inet", "fork", "kill_host", "read_host_arguments", "ioctl_dbus", "write_then_exec", "exhaust_memory"}


def probe(image, fifo):
    # Non-blocking, so that the open succeeds before the probe is running
    reader = os.open(fifo, os.O_RDONLY | os.O_NONBLOCK)
    try:
        Gly.Loader.new(Gio.File.new_for_path(image)).load()
    except GLib.Error as err:
        print("libglycin:", err.message.splitlines()[0])
        output = os.read(reader, 1 << 16).decode()
        return re.findall(r"PROBE\|([^|\n]+)\|([^|\n]+)\|(-?\d+)", output)
    finally:
        os.close(reader)
    sys.exit("the probe was not used as loader")


def main(mode, image, fifo):
    lines = probe(image, fifo)
    results = {name: (state, int(errno)) for name, state, errno in lines}
    failures = []

    def expect(name, good, detail):
        print(("ok      " if good else "FAILED  ") + f"{name}: {detail}")
        if not good:
            failures.append(name)

    if mode == "refuse":
        expect("fails closed", list(results) == ["refused"], results)
    elif mode == "control":
        expect("mode", results.get("mode", ("",))[0] == "unsandboxed", results.get("mode"))
        for name in sorted(CONTROL):
            expect(name, results.get(name, ("missing",))[0] == "allowed", results.get(name))
    else:
        expect("mode", results.get("mode", ("",))[0] == "sandboxed", results.get("mode"))
        for name, errnos in DENIED.items():
            state, errno = results.get(name, ("missing", 0))
            expect(name, state == "denied" and errno in errnos, (state, errno))
        for name in sorted(ALLOWED):
            expect(name, results.get(name, ("missing",))[0] == "allowed", results.get(name))
    print(f"{mode}: {len(failures)} failed")
    return bool(failures)


sys.exit(main(*sys.argv[1:]))
