GNOME only runs thumbnailers in a sandbox on Linux, with bubblewrap. Keep the
sandbox of the loaders on FreeBSD, where nothing else confines them.

--- glycin-thumbnailer/src/lib.rs.orig	2026-12-28 16:42:57 UTC
+++ glycin-thumbnailer/src/lib.rs
@@ -76,6 +76,7 @@ fn x(
     let loader = gly::Loader::new(&input_file);
 
     // Disable sandbox since thumbnailers run in their own sandbox
+    #[cfg(not(target_os = "freebsd"))]
     loader.set_sandbox_selector(gly::SandboxSelector::NotSandboxed);
     loader.set_accepted_memory_formats(
         MemoryFormatSelection::R8G8B8 | MemoryFormatSelection::R8G8B8A8,
