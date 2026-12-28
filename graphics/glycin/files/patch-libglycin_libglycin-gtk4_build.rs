Set the soname like on Linux.

--- libglycin/libglycin-gtk4/build.rs.orig	2026-11-03 11:57:32 UTC
+++ libglycin/libglycin-gtk4/build.rs
@@ -5,7 +5,7 @@ fn main() {
 
     match (target_os.as_str(), target_env.as_str()) {
         // Set soname of library
-        ("linux", _) => {
+        ("linux" | "freebsd", _) => {
             println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libglycin-gtk4-{major}.so.0")
         }
         ("macos", _) => println!(
