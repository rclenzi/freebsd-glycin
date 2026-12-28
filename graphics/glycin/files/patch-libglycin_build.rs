Set the soname like on Linux.

--- libglycin/build.rs.orig	2026-11-03 11:57:32 UTC
+++ libglycin/build.rs
@@ -5,7 +5,9 @@ fn main() {
 
     match (target_os.as_str(), target_env.as_str()) {
         // Set soname of library
-        ("linux", _) => println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libglycin-{major}.so.0"),
+        ("linux" | "freebsd", _) => {
+            println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libglycin-{major}.so.0")
+        }
         ("macos", _) => println!(
             "cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/libglycin-{major}.0.dylib"
         ),
