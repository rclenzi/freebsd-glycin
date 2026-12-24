--- cargo-crates/glycin-core-4.0.5/src/lib.rs.orig	2006-07-24 01:21:28 UTC
+++ cargo-crates/glycin-core-4.0.5/src/lib.rs
@@ -54,7 +54,10 @@ mod pool_shim;
 mod pool;
 #[cfg(not(feature = "external"))]
 mod pool_shim;
-#[cfg(feature = "external")]
+#[cfg(all(feature = "external", target_os = "freebsd"))]
+#[path = "sandbox_freebsd.rs"]
+mod sandbox;
+#[cfg(all(feature = "external", not(target_os = "freebsd")))]
 mod sandbox;
 mod source;
 mod util;
