--- cargo-crates/glycin-utils-5.0.1/src/lib.rs.orig	2006-07-24 01:21:28 UTC
+++ cargo-crates/glycin-utils-5.0.1/src/lib.rs
@@ -18,6 +18,9 @@ pub mod instruction_handler;
 pub mod image_rs;
 #[cfg(all(feature = "loader-utils", feature = "external"))]
 pub mod instruction_handler;
+#[cfg(all(feature = "external", target_os = "freebsd"))]
+#[doc(hidden)]
+pub mod capsicum;
 mod memory;
 pub mod safe_math;
 
