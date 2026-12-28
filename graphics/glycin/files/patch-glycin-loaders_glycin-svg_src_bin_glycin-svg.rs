Open the directories with fonts and linked files before the sandbox is entered.

Also report images that are too large as an error. Without an answer, the
application waits forever. This affects all platforms.

--- glycin-loaders/glycin-svg/src/bin/glycin-svg.rs.orig	2026-11-03 11:57:32 UTC
+++ glycin-loaders/glycin-svg/src/bin/glycin-svg.rs
@@ -14,8 +14,23 @@ pub const RSVG_MAX_SIZE: u32 = 32_767;
 /// <https://gitlab.gnome.org/GNOME/librsvg/-/issues/938>
 pub const RSVG_MAX_SIZE: u32 = 32_767;
 
+#[cfg(not(target_os = "freebsd"))]
 init_main_loader!(ImgDecoder);
 
+#[cfg(target_os = "freebsd")]
+#[path = "../freebsd.rs"]
+mod freebsd;
+
+#[cfg(target_os = "freebsd")]
+fn main() {
+    freebsd::prepare();
+    DbusServer::spawn_loader::<ImgDecoder>(format!(
+        "{} v{}",
+        env!("CARGO_PKG_NAME"),
+        env!("CARGO_PKG_VERSION")
+    ));
+}
+
 #[derive(Default)]
 pub struct ImgDecoder {
     thread: Mutex<Option<ImgDecoderDetails>>,
@@ -85,6 +100,11 @@ pub fn thread<B: ByteData>(
 
         // librsvg does not currently support larger images
         if instr.total_size.0 > RSVG_MAX_SIZE || instr.total_size.1 > RSVG_MAX_SIZE {
+            // The other side waits for exactly one answer per instruction
+            let err = ProcessError::expected(&format!(
+                "SVG is larger than {RSVG_MAX_SIZE} pixels, which is not supported"
+            ));
+            frame_send.send(Err(err)).unwrap();
             continue;
         }
 
