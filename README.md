# glycin for FreeBSD, sandboxed with Capsicum

A FreeBSD port of [glycin](https://gitlab.gnome.org/GNOME/glycin) 2.2.6, the
image decoding library of GNOME, that keeps the image decoders in separate
processes and confines them with capsicum(4).

Upstream only sandboxes the decoders on Linux, with bubblewrap and seccomp. On
other systems, glycin 2.2 links them into the application, without a sandbox. A
bug in one decoder then affects the whole application.

This port is not part of the official FreeBSD ports tree yet.

## What the sandbox does

A decoder process (a "loader") confines itself before it accepts any request:

| Layer | Effect |
|---|---|
| `cap_enter(2)` | no access to files, processes, or network addresses |
| `cap_rights_limit(2)` | only the rights that are needed on the D-Bus socket and stdio |
| `RLIMIT_SBSIZE=0` | no new sockets; `listen(2)` alone would open a TCP port |
| `RLIMIT_AS`, `NOFILE`, `NPROC`, `FSIZE`, `CORE` | limits memory and open files; no fork, file writes, or core dumps |
| `procctl(2)` | no debugging, no W+X memory, exits together with the application |

- **Fails closed.** A loader exits if any layer can't be applied.
- **Verified by the application.** Before libglycin sends an image, it asks the
  kernel whether the loader is in capability mode, and rejects it if not.
- **SVG still works.** Fonts, and files next to an image if the application
  allows it, are available through read-only directory descriptors.

See [docs/design.md](docs/design.md) for the reasons and the known limits.

## Building

The port expects a FreeBSD ports tree. It was tested on FreeBSD 15.2 amd64, also
with `poudriere testport` in a clean environment with the official packages.

```sh
cp -R graphics/glycin /usr/ports/graphics/
cd /usr/ports/graphics/glycin
make package
```

Rust 1.100 or later is required, as by the ports tree itself, which builds it if
the installed one is older.

To debug a loader without sandbox, set
`GLYCIN_DISABLE_SANDBOX=i-know-the-risks` in the environment.

## Tests

`make test` in the port decodes the test images of glycin with the loaders that
were built. The tests in this repository go further and also try to break out of
the sandbox.

They use the staged build, so nothing has to be installed. They need
Python 3 with PyGObject, GTK 4, the DejaVu fonts, and `dbus-run-session`.

```sh
export PORTSDIR=/usr/ports WRKDIRPREFIX=/tmp/wrk
port=$PWD/graphics/glycin
make -C $port stage
wrk=$(make -C $port -V WRKDIR)
tests/build-tests.sh $port $wrk/glycin-2.2.6 /tmp/glycin-tests
tests/run.sh $wrk/glycin-2.2.6 $wrk/stage /tmp/glycin-tests
```

They cover 21 attempts to escape from the sandbox, the same attempts without
sandbox as a control, the state of live loader processes for 22 image files,
fonts and linked files in SVG, thumbnails, and all 38 tests of glycin itself. On
2026-12-28, all 110 checks passed on FreeBSD 15.2 amd64, with the GNOME 51
libraries of [bsd-cubed](https://github.com/denislemire/bsd-cubed).

Nautilus 51.2 made thumbnails for 7 formats with glycin-thumbnailer, and all
loaders were confined. The tests of Loupe are in the repository of its port, see
below.

Not tested: aarch64, other graphical applications, and a real exploit in a decoder.

## Applications

Applications that use the glycin library of the system, such as Nautilus, use the
sandbox without changes. Those that contain their own copy of the glycin crate
have to be rebuilt with the patches of this port.
[freebsd-loupe](https://github.com/rclenzi/freebsd-loupe) does that for Loupe
51.2, the image viewer of GNOME.

## Upgrading from glycin 2.1

Applications that bundle an older glycin crate, such as Loupe 50, work with
these loaders, but have to be rebuilt to verify the sandbox. Until then, they
are expected not to open DDS images, because the MIME type changed.

## License

- The patches in `graphics/glycin/files` have the same license as glycin:
  [MPL-2.0](LICENSES/MPL-2.0.txt) OR
  [LGPL-2.1-or-later](LICENSES/LGPL-2.1-or-later.txt).
- Everything else, such as the other files of the port, the tests, and the
  documentation, is licensed as [BSD-2-Clause](LICENSE), like the FreeBSD ports
  tree.
