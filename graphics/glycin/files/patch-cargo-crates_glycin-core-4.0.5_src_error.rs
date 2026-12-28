libseccomp only exists on Linux.

--- cargo-crates/glycin-core-4.0.5/src/error.rs.orig	2006-07-24 01:21:28 UTC
+++ cargo-crates/glycin-core-4.0.5/src/error.rs
@@ -203,7 +203,7 @@ pub(crate) enum ErrorKind {
     StrideTooSmall(String),
     #[error("Width or height is zero: {0}")]
     WidgthOrHeightZero(String),
-    #[cfg(feature = "external")]
+    #[cfg(all(feature = "external", not(target_os = "freebsd")))]
     #[error("Seccomp: {0}")]
     Seccomp(Arc<libseccomp::error::SeccompError>),
     #[error("ICC profile: {0}")]
@@ -281,7 +281,7 @@ impl From<Arc<std::io::Error>> for ErrorKind {
     }
 }
 
-#[cfg(feature = "external")]
+#[cfg(all(feature = "external", not(target_os = "freebsd")))]
 impl From<libseccomp::error::SeccompError> for ErrorKind {
     fn from(err: libseccomp::error::SeccompError) -> Self {
         Self::Seccomp(Arc::new(err))
