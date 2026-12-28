libheif loads its codec plugins from files when it is initialized, which has to
happen before the sandbox is entered.

--- glycin-loaders/glycin-heif/src/main.rs.orig	2026-11-03 11:57:32 UTC
+++ glycin-loaders/glycin-heif/src/main.rs
@@ -14,7 +14,19 @@ use crate::editing::ImgEditor;
 
 use crate::editing::ImgEditor;
 
+#[cfg(not(target_os = "freebsd"))]
 init_main_loader_editor!(ImgDecoder, ImgEditor);
+
+#[cfg(target_os = "freebsd")]
+fn main() {
+    // Codec plugins can't be loaded anymore once the sandbox is active
+    let _libheif = LibHeif::new();
+    DbusServer::spawn_loader_editor::<ImgDecoder, ImgEditor>(format!(
+        "{} v{}",
+        env!("CARGO_PKG_NAME"),
+        env!("CARGO_PKG_VERSION")
+    ));
+}
 
 type FrameReceiver = Receiver<Result<(Frame<SharedMemory>, bool), ProcessError>>;
 type FrameSender = Sender<Result<(Frame<SharedMemory>, bool), ProcessError>>;
