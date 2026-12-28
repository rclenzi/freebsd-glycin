On FreeBSD, replace the sandbox that is based on bubblewrap and seccomp, and
leave out the module that is only used by it.

--- cargo-crates/glycin-core-4.0.5/src/lib.rs.orig	2006-07-24 01:21:28 UTC
+++ cargo-crates/glycin-core-4.0.5/src/lib.rs
@@ -45,7 +45,7 @@ mod error;
 #[cfg(not(feature = "external"))]
 mod dbus_shim;
 mod error;
-#[cfg(feature = "external")]
+#[cfg(all(feature = "external", not(target_os = "freebsd")))]
 mod fontconfig;
 mod icc;
 mod main_context;
@@ -55,6 +55,7 @@ mod pool_shim;
 #[cfg(not(feature = "external"))]
 mod pool_shim;
 #[cfg(feature = "external")]
+#[cfg_attr(target_os = "freebsd", path = "sandbox_freebsd.rs")]
 mod sandbox;
 mod source;
 mod util;
