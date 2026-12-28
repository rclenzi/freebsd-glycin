Add the module with the capsicum(4) sandbox.

--- cargo-crates/glycin-utils-5.0.1/src/lib.rs.orig	2006-07-24 01:21:28 UTC
+++ cargo-crates/glycin-utils-5.0.1/src/lib.rs
@@ -10,6 +10,9 @@ mod builtin;
 mod api;
 #[cfg(feature = "builtin")]
 mod builtin;
+#[cfg(all(feature = "external", target_os = "freebsd"))]
+#[doc(hidden)]
+pub mod capsicum;
 pub mod editing;
 pub mod error;
 #[cfg(feature = "external")]
