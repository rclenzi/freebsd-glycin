Enter the capsicum(4) sandbox before the loader connects to its host, and exit
if that fails. The SIGSYS handler reports system calls that were blocked by
seccomp, which only exists on Linux.

--- cargo-crates/glycin-utils-5.0.1/src/instruction_handler.rs.orig	2006-07-24 01:21:28 UTC
+++ cargo-crates/glycin-utils-5.0.1/src/instruction_handler.rs
@@ -1,10 +1,12 @@
 // Copyright (c) 2024 GNOME Foundation Inc.
 
+#[cfg(not(target_os = "freebsd"))]
 use std::ffi::{c_int, c_void};
 use std::os::fd::FromRawFd;
 use std::os::unix::net::UnixStream;
 use std::sync::Mutex;
 
+#[cfg(not(target_os = "freebsd"))]
 use nix::libc::{c_uint, siginfo_t};
 
 use crate::{Editor, Loader, VoidEditorImplementation, api};
@@ -38,12 +40,20 @@ impl DbusServer {
         log::info!("Loader {description} startup");
 
         let mut dbus_fd_str = None;
-        let mut args = std::env::args().skip(1);
+        #[cfg(target_os = "freebsd")]
+        let mut sandboxed = true;
+        // Not all arguments have to be UTF-8, for example paths
+        let mut args = std::env::args_os().skip(1);
         while let Some(arg) = args.next() {
-            match arg.as_str() {
+            match arg.to_string_lossy().as_ref() {
                 "--dbus-fd" => {
-                    dbus_fd_str = args.next();
+                    dbus_fd_str = args.next().map(|x| x.to_string_lossy().into_owned());
                 }
+                #[cfg(target_os = "freebsd")]
+                "--no-sandbox" => sandboxed = false,
+                // Only of interest for loaders that support it
+                #[cfg(target_os = "freebsd")]
+                "--ro-dir" => drop(args.next()),
 
                 _ => {
                     log::warn!("Stopping command line parsing at unknown argument: {arg:?}");
@@ -62,6 +72,17 @@ impl DbusServer {
             std::process::exit(2);
         };
 
+        // Has to happen before the connection exists, so that no request can be
+        // processed outside of the sandbox.
+        #[cfg(target_os = "freebsd")]
+        if sandboxed {
+            if let Err(err) = crate::capsicum::enter(dbus_fd) {
+                eprintln!("glycin sandbox: Refusing to run without sandbox: {err}");
+                std::process::exit(3);
+            }
+            log::info!("Capsicum sandbox active");
+        }
+
         log::debug!("Creating zbus connection to glycin");
 
         let unix_stream: UnixStream = unsafe { UnixStream::from_raw_fd(dbus_fd) };
@@ -105,6 +126,7 @@ impl DbusServer {
     }
 }
 
+#[cfg(not(target_os = "freebsd"))]
 #[allow(non_camel_case_types)]
 extern "C" fn sigsys_handler(_: c_int, info: *mut siginfo_t, _: *mut c_void) {
     // Reimplement siginfo_t since the libc crate doesn't support _sigsys
@@ -140,6 +162,7 @@ extern "C" fn sigsys_handler(_: c_int, info: *mut sigi
     }
 }
 
+#[cfg(not(target_os = "freebsd"))]
 fn setup_sigsys_handler() {
     let mut mask = nix::sys::signal::SigSet::empty();
     mask.add(nix::sys::signal::Signal::SIGSYS);
@@ -159,6 +182,7 @@ pub extern "C" fn pre_main() {
 
 #[allow(dead_code)]
 pub extern "C" fn pre_main() {
+    #[cfg(not(target_os = "freebsd"))]
     setup_sigsys_handler();
 }
 
@@ -194,6 +218,7 @@ macro_rules! init_main_loader_editor {
     };
 }
 
+#[cfg(not(target_os = "freebsd"))]
 fn libc_eprint(s: &str) {
     unsafe {
         libc::write(
