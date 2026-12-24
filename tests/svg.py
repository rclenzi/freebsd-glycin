"""Check text in SVG files, and that oversized ones don't block the application.

usage: svg.py TEST_IMAGE_DIR
"""
import os
import signal
import sys
import tempfile

import gi

gi.require_version("Gdk", "4.0")
gi.require_version("Gly", "2")
gi.require_version("GlyGtk4", "2")
from gi.repository import Gdk, Gio, GLib, Gly, GlyGtk4  # noqa: E402


def pixels(path):
    texture = GlyGtk4.frame_get_texture(Gly.Loader.new(Gio.File.new_for_path(path)).load().next_frame())
    download = Gdk.TextureDownloader.new(texture)
    download.set_format(Gdk.MemoryFormat.R8G8B8A8_PREMULTIPLIED)
    return bytes(download.download_bytes()[0].get_data())


def expect(name, good, detail=""):
    good = bool(good)
    print(("ok      " if good else "FAILED  ") + name, detail)
    return good


def error_of(function, *args):
    """Return the error message, or None. Waiting forever ends the whole test."""
    signal.signal(signal.SIGALRM, signal.SIG_DFL)
    signal.alarm(20)
    try:
        function(*args)
    except GLib.Error as err:
        return err.message
    finally:
        signal.alarm(0)
    return None


def oversized(images):
    """librsvg only supports sizes up to 32767. Everything else has to be an error."""
    print("testing oversized images, a hang ends the test with SIGALRM", flush=True)
    image = Gly.Loader.new(Gio.File.new_for_path(f"{images}/color/color.svg")).load()
    request = Gly.FrameRequest.new()
    request.set_scale(44000, 44000)
    good = expect("oversized scale is an error", error_of(image.get_specific_frame, request))
    request = Gly.FrameRequest.new()
    request.set_scale(60, 40)
    good &= expect("image is still usable", error_of(image.get_specific_frame, request) is None)

    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "large.svg")
        with open(path, "w", encoding="utf-8") as file:
            file.write('<svg xmlns="http://www.w3.org/2000/svg" width="40000" height="40000"/>')
        image = Gly.Loader.new(Gio.File.new_for_path(path)).load()
        return good & expect("oversized file is an error", error_of(image.next_frame))


def text(images):
    image, reference = pixels(f"{images}/fonts/fonts.svg"), pixels(f"{images}/fonts.png")
    if len(image) != len(reference):
        sys.exit("FAILED  size differs")
    # Same limit as in the test suite of glycin, but a missing text is below it
    # as well. Therefore, also look at how much is drawn at all.
    deviation = sum(abs(x - y) for x, y in zip(image, reference)) / len(image)
    drawn = sum(image[3::4]) / max(sum(reference[3::4]), 1)
    good = deviation < 0.5 and 0.95 < drawn < 1.05
    return expect("text", good, f"deviation {deviation:.3f}, drawn {drawn:.1%} of the reference")


sys.exit(not (text(sys.argv[1]) & oversized(sys.argv[1])))
