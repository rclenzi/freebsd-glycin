# Design

## Structure

The FreeBSD code is kept in new files where possible, so that it is easy to move
to the next release of glycin.

| File | Purpose |
|---|---|
| `glycin-utils/src/capsicum.rs` | the sandbox, entered by every loader before it connects to D-Bus |
| `glycin-core/src/sandbox_freebsd.rs` | replaces `sandbox.rs`: spawns loaders, and checks that they are confined |
| `glycin-svg/src/freebsd.rs` | access to fonts and linked files in capability mode |

The other patches select the external loaders on FreeBSD, make libseccomp
optional, and set the soname of the libraries. Each patch starts with the reason
for it.

## Decisions

| Problem | Solution |
|---|---|
| Text in SVG was drawn as boxes, because libraries open fonts by path | Open the directories before `cap_enter(2)`. `open`, `stat`, `access`, and `realpath` in the glycin-svg executable take precedence over libc and use `openat(2)` on them |
| `listen(2)` is allowed in capability mode and picks a port on its own, which makes the process reachable from the network | `RLIMIT_SBSIZE=0` prevents new sockets |
| A loader that does not confine itself was accepted | libglycin checks `KI_CRF_CAPABILITY_MODE` before the first request |
| glycin-thumbnailer turns the sandbox off, because GNOME runs thumbnailers in bubblewrap. That is only the case on Linux | The sandbox stays on |
| `fcntl(F_SETOWN)` can direct signals at the application | Loaders run in their own session |
| W^X can only be turned on for the next `execve(2)` | The application requests it before it starts the loader |
| `RLIMIT_KQUEUES` counts the kqueues of the user, and broke GLib | Not used |
| The LTO feature of the ports tree sets `panic=abort`, but glycin turns panics into errors for a single image | The port sets `panic=unwind` |
| Codec plugins of libheif, such as dav1d, can't be loaded in capability mode | libheif is initialized before |
| An SVG above 32767 pixels blocked the application forever (upstream bug) | Report an error. The idea is from [bsd-cubed](https://github.com/denislemire/bsd-cubed) |

The functions that replace `open` and others must not move to glycin-utils. It
is also part of libglycin, and would replace them in every application.

## Known limits

Other packages, such as gdk-pixbuf2 and libheif, install thumbnailers for some of
the same image types. GNOME uses the first one that it finds, so thumbnails can
still be made without a sandbox when glycin is installed.

Same as with the sandbox of upstream on Linux:

- If an application exposes the directory of an image, which is off by default,
  the loader can read everything below it. For an SVG directly in the home
  directory, that is the whole home directory.
- A loader that is reused sees later images of the same application.
- Memory in anonymous shared memory objects does not count for `RLIMIT_AS`.

Only on FreeBSD:

- Fonts without a valid cache are scanned by fontconfig before the sandbox is
  entered.
- Loaders refuse to run under ktrace(1) and truss(1).
- The host name and host UUID are readable.

An SVG in a directory whose name is not valid UTF-8 can't be opened if the
application exposes that directory. This is a bug in glycin 2.2.6, and also
happens without the sandbox.
