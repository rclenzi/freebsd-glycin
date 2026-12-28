FreeBSD counterpart of sandbox.rs, with the same interface. It starts the loader
processes, which then confine themselves with capsicum(4).

--- cargo-crates/glycin-core-4.0.5/src/sandbox_freebsd.rs.orig	2026-12-24 05:00:02 UTC
+++ cargo-crates/glycin-core-4.0.5/src/sandbox_freebsd.rs
@@ -0,0 +1,184 @@
+//! Spawns loader processes on FreeBSD.
+//!
+//! Loaders enter Capsicum capability mode on their own, see `capsicum.rs` in
+//! `glycin-utils`. This side only applies what must be in place before execve(2).
+
+use std::ffi::{c_int, c_void};
+use std::io;
+use std::os::fd::{AsRawFd, RawFd};
+use std::os::unix::net::UnixStream;
+use std::os::unix::process::CommandExt;
+use std::path::PathBuf;
+use std::process::{Command, Stdio};
+
+use crate::config::ConfigEntry;
+use crate::error::ErrorKind;
+use crate::{Error, SandboxMechanism};
+
+const INHERITED_ENVIRONMENT_VARIABLES: &[&str] = &["RUST_BACKTRACE", "RUST_LOG", "XDG_RUNTIME_DIR"];
+
+/// Needed to find the fonts and the font cache of the user
+const FONTCONFIG_ENVIRONMENT_VARIABLES: &[&str] = &[
+    "HOME",
+    "XDG_CACHE_HOME",
+    "XDG_CONFIG_HOME",
+    "XDG_DATA_HOME",
+    "FONTCONFIG_FILE",
+    "FONTCONFIG_PATH",
+];
+
+pub struct Sandbox {
+    sandbox_mechanism: SandboxMechanism,
+    config_entry: ConfigEntry,
+    exec: PathBuf,
+    dbus_socket: UnixStream,
+    ro_bind_extra: Vec<PathBuf>,
+}
+
+static_assertions::assert_impl_all!(Sandbox: Send, Sync);
+
+pub struct SpawnedSandbox {
+    pub command: Command,
+    // Keep the socket open until the process has been spawned
+    pub _dbus_socket: UnixStream,
+}
+
+static_assertions::assert_impl_all!(SpawnedSandbox: Send, Sync);
+
+impl Sandbox {
+    pub fn new(
+        sandbox_mechanism: SandboxMechanism,
+        config_entry: ConfigEntry,
+        dbus_socket: UnixStream,
+    ) -> Result<Self, Error> {
+        Ok(Self {
+            sandbox_mechanism,
+            exec: config_entry
+                .exec()
+                .map(|x| x.to_path_buf())
+                .ok_or(ErrorKind::ExpectedBinaryProcessor.err())?,
+            config_entry,
+            dbus_socket,
+            ro_bind_extra: Vec::new(),
+        })
+    }
+
+    pub fn add_ro_bind(&mut self, path: PathBuf) {
+        self.ro_bind_extra.push(path);
+    }
+
+    pub async fn spawn(self) -> Result<SpawnedSandbox, Error> {
+        let dbus_fd = self.dbus_socket.as_raw_fd();
+
+        let mut command = Command::new(&self.exec);
+        command.env_clear();
+        inherit_environment(&mut command, INHERITED_ENVIRONMENT_VARIABLES);
+        if self.config_entry.fontconfig() {
+            inherit_environment(&mut command, FONTCONFIG_ENVIRONMENT_VARIABLES);
+        }
+
+        // Has to stay first: older loaders stop at the first unknown argument
+        command.arg("--dbus-fd").arg(dbus_fd.to_string());
+        for dir in &self.ro_bind_extra {
+            command.arg("--ro-dir").arg(dir);
+        }
+        if matches!(self.sandbox_mechanism, SandboxMechanism::NotSandboxed) {
+            command.arg("--no-sandbox");
+        }
+
+        command
+            .current_dir("/")
+            .stdin(Stdio::piped())
+            .stdout(Stdio::piped())
+            .stderr(Stdio::piped());
+
+        // SAFETY: Only async-signal-safe system calls are used, without allocating.
+        unsafe {
+            command.pre_exec(move || prepare_exec(dbus_fd));
+        }
+
+        Ok(SpawnedSandbox {
+            command,
+            _dbus_socket: self.dbus_socket,
+        })
+    }
+
+    /// Capability mode is always available, there is no bwrap to probe
+    pub async fn check_bwrap_syscalls_blocked() -> bool {
+        false
+    }
+}
+
+/// Check that a loader has entered capability mode, which can't be undone
+///
+/// Loaders confine themselves. Without this check, a loader that doesn't would
+/// go unnoticed, for example one that was built without support for it.
+pub fn verify_capability_mode(pid: libc::pid_t) -> io::Result<()> {
+    const SIZE: usize = size_of::<libc::kinfo_proc>();
+
+    let name = [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_PID, pid];
+    // SAFETY: kinfo_proc is plain data, for which zero is a valid value.
+    let mut info: libc::kinfo_proc = unsafe { std::mem::zeroed() };
+    let mut len = SIZE;
+    // SAFETY: `info` is valid for writes of `len` bytes, and nothing is set.
+    check(unsafe {
+        libc::sysctl(
+            name.as_ptr(),
+            name.len() as libc::c_uint,
+            (&raw mut info).cast(),
+            &mut len,
+            std::ptr::null(),
+            0,
+        )
+    })?;
+
+    let flag = libc::KI_CRF_CAPABILITY_MODE as libc::c_uint;
+    if len == SIZE && info.ki_pid == pid && info.ki_cr_flags & flag != 0 {
+        Ok(())
+    } else {
+        Err(io::Error::other("Loader did not enter the sandbox"))
+    }
+}
+
+fn inherit_environment(command: &mut Command, names: &[&str]) {
+    for name in names {
+        if let Some(value) = std::env::var_os(name) {
+            command.env(name, value);
+        }
+    }
+}
+
+/// Runs in the child between fork(2) and execve(2)
+fn prepare_exec(dbus_fd: RawFd) -> io::Result<()> {
+    // Die with the host
+    procctl(libc::PROC_PDEATHSIG_CTL, libc::SIGKILL)?;
+    // Only takes effect for the address space created by the next execve(2)
+    procctl(libc::PROC_WXMAP_CTL, libc::PROC_WX_MAPPINGS_DISALLOW_EXEC)?;
+
+    // SAFETY: None of the calls accesses memory.
+    unsafe {
+        // Processes can direct signals like SIGIO at others in their session
+        check(libc::setsid())?;
+        check(libc::close_range(
+            3,
+            libc::c_uint::MAX,
+            libc::CLOSE_RANGE_CLOEXEC as c_int,
+        ))?;
+        // The D-Bus socket is the only descriptor the loader gets
+        check(libc::fcntl(dbus_fd, libc::F_SETFD, 0))
+    }
+}
+
+fn procctl(cmd: c_int, mut value: c_int) -> io::Result<()> {
+    let data: *mut c_int = &mut value;
+    // SAFETY: The commands used here read one int, which outlives the call.
+    check(unsafe { libc::procctl(libc::P_PID, 0, cmd, data.cast::<c_void>()) })
+}
+
+fn check(ret: c_int) -> io::Result<()> {
+    if ret == -1 {
+        Err(io::Error::last_os_error())
+    } else {
+        Ok(())
+    }
+}
