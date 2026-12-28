Loaders confine themselves on FreeBSD. Ask the kernel whether that has happened
before an image is sent, and stop loaders that are not in capability mode.

--- cargo-crates/glycin-core-4.0.5/src/dbus.rs.orig	2006-07-24 01:21:28 UTC
+++ cargo-crates/glycin-core-4.0.5/src/dbus.rs
@@ -208,6 +208,19 @@ impl<P: DBusProxy> RemoteProcess<P> {
 
         let dbus_connection = dbus_result.await?;
 
+        // Has to happen before the first request, which contains the image
+        #[cfg(target_os = "freebsd")]
+        if !matches!(sandbox_mechanism, SandboxMechanism::NotSandboxed)
+            && let Err(err) = crate::sandbox::verify_capability_mode(subprocess_id.as_raw())
+        {
+            let _result = signal::kill(subprocess_id, signal::Signal::SIGKILL);
+            return Err(ErrorKind::StdIoError {
+                err: Arc::new(err),
+                info: String::from("Sandbox check"),
+            }
+            .err());
+        }
+
         let dbus_connection_task = spawn(glib::clone!(
             #[strong]
             dbus_connection,
