Upstream only runs image loaders as separate, sandboxed processes on Linux, and
links them into the application elsewhere. Use separate processes on FreeBSD
too, where capsicum(4) replaces bubblewrap and seccomp.

--- cargo-crates/glycin-4.0.5/src/lib.rs.orig	2006-07-24 01:21:28 UTC
+++ cargo-crates/glycin-4.0.5/src/lib.rs
@@ -52,7 +52,7 @@
 //! [`gtk4::Image::from_paintable()`]: https://gtk-rs.org/gtk4-rs/git/docs/gtk4/struct.Image.html#method.from_paintable
 //! [loaders]: https://gitlab.gnome.org/GNOME/glycin#supported-image-formats
 
-#[cfg(not(target_os = "linux"))]
+#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
 pub use glycin_builtin::*;
-#[cfg(target_os = "linux")]
+#[cfg(any(target_os = "linux", target_os = "freebsd"))]
 pub use glycin_external::*;
