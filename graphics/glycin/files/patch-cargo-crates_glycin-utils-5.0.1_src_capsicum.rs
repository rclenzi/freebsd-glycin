--- cargo-crates/glycin-utils-5.0.1/src/capsicum.rs.orig	2026-12-24 05:00:02 UTC
+++ cargo-crates/glycin-utils-5.0.1/src/capsicum.rs
@@ -0,0 +1,223 @@
+//! Capsicum sandbox for loader processes on FreeBSD.
+//!
+//! The loader confines itself before it talks to its host, so no image data is
+//! ever handled outside of capability mode. Every step is mandatory: the caller
+//! must terminate the process if [`enter`] fails.
+
+use std::ffi::{CStr, c_int, c_void};
+use std::io;
+use std::os::fd::RawFd;
+
+#[doc(hidden)]
+pub use libc;
+
+const MIB: u64 = 1024 * 1024;
+
+/// Enough for a directory descriptor per font directory
+const MAX_OPEN_FILES: u64 = 4096;
+
+/// A sandbox layer that could not be applied
+#[derive(Debug)]
+pub struct SandboxError {
+    step: &'static str,
+    source: io::Error,
+}
+
+impl std::fmt::Display for SandboxError {
+    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
+        write!(f, "{}: {}", self.step, self.source)
+    }
+}
+
+impl std::error::Error for SandboxError {}
+
+/// Confine the current process. This can't be undone.
+pub fn enter(dbus_fd: RawFd) -> Result<(), SandboxError> {
+    harden_process()?;
+    limit_resources()?;
+    limit_descriptors(dbus_fd)?;
+
+    // SAFETY: cap_enter() takes no arguments.
+    check("cap_enter", unsafe { libc::cap_enter() })?;
+
+    let mut mode: libc::c_uint = 0;
+    // SAFETY: `mode` is valid for writes for the duration of the call.
+    check("cap_getmode", unsafe { libc::cap_getmode(&mut mode) })?;
+    if mode != 1 {
+        return Err(SandboxError {
+            step: "cap_getmode",
+            source: io::Error::other("process is not in capability mode"),
+        });
+    }
+
+    Ok(())
+}
+
+fn check(step: &'static str, ret: c_int) -> Result<(), SandboxError> {
+    if ret == 0 {
+        Ok(())
+    } else {
+        Err(SandboxError {
+            step,
+            source: io::Error::last_os_error(),
+        })
+    }
+}
+
+/// Block debuggers and core dumps, and never let mprotect(2) add permissions
+///
+/// W^X has to be requested before execve(2), so the host does that.
+fn harden_process() -> Result<(), SandboxError> {
+    procctl(
+        "PROC_TRACE_CTL",
+        libc::PROC_TRACE_CTL,
+        libc::PROC_TRACE_CTL_DISABLE,
+    )?;
+    procctl(
+        "PROC_PROTMAX_CTL",
+        libc::PROC_PROTMAX_CTL,
+        libc::PROC_PROTMAX_FORCE_ENABLE,
+    )
+}
+
+fn procctl(step: &'static str, cmd: c_int, mut value: c_int) -> Result<(), SandboxError> {
+    let data: *mut c_int = &mut value;
+    // SAFETY: Both commands read one int, which outlives the call.
+    check(step, unsafe {
+        libc::procctl(libc::P_PID, 0, cmd, data.cast::<c_void>())
+    })
+}
+
+fn limit_resources() -> Result<(), SandboxError> {
+    // RLIMIT_KQUEUES is not used: it counts the kqueues of the whole user, so a
+    // low value breaks loaders that depend on GLib.
+    set_limit("RLIMIT_CORE", libc::RLIMIT_CORE, 0)?;
+    set_limit("RLIMIT_FSIZE", libc::RLIMIT_FSIZE, 0)?;
+    // The lowest possible value, which this process already uses up
+    set_limit("RLIMIT_NPROC", libc::RLIMIT_NPROC, 1)?;
+    set_limit("RLIMIT_NOFILE", libc::RLIMIT_NOFILE, MAX_OPEN_FILES)?;
+    // Capability mode denies bind(2) and connect(2), but listen(2) on a new
+    // socket picks a port on its own and makes the process reachable from the
+    // network. Without buffer space, no socket can be created at all.
+    set_limit("RLIMIT_SBSIZE", libc::RLIMIT_SBSIZE, 0)?;
+    set_limit("RLIMIT_AS", libc::RLIMIT_AS, memory_limit())
+}
+
+fn set_limit(step: &'static str, resource: c_int, max: u64) -> Result<(), SandboxError> {
+    let mut limit = libc::rlimit {
+        rlim_cur: 0,
+        rlim_max: 0,
+    };
+    // SAFETY: `limit` is valid for writes for the duration of the call.
+    check(step, unsafe { libc::getrlimit(resource, &mut limit) })?;
+
+    // Never raise a stricter limit that was inherited
+    let max = libc::rlim_t::try_from(max)
+        .unwrap_or(libc::rlim_t::MAX)
+        .min(limit.rlim_max);
+    let limit = libc::rlimit {
+        rlim_cur: max,
+        rlim_max: max,
+    };
+    // SAFETY: `limit` is a valid rlimit.
+    check(step, unsafe { libc::setrlimit(resource, &limit) })
+}
+
+/// Address space limit in bytes, using the same policy as on Linux
+fn memory_limit() -> u64 {
+    let available = available_memory().unwrap_or(1024 * MIB);
+    // Consider at most 20 GB, keep 200 MB free, and use 80% of the rest
+    let considered = available.min(20 * 1024 * MIB).saturating_sub(200 * MIB);
+    // The mapped libraries alone need a few hundred MB of address space
+    (considered / 10 * 8).max(512 * MIB)
+}
+
+/// Memory that is free or can be reclaimed, including the ZFS ARC
+fn available_memory() -> Option<u64> {
+    let pages = [
+        c"vm.stats.vm.v_free_count",
+        c"vm.stats.vm.v_inactive_count",
+        c"vm.stats.vm.v_laundry_count",
+    ]
+    .into_iter()
+    .try_fold(0_u64, |sum, name| Some(sum.saturating_add(sysctl(name)?)))?;
+
+    let arc = sysctl(c"kstat.zfs.misc.arcstats.size").unwrap_or(0);
+    let arc_min = sysctl(c"kstat.zfs.misc.arcstats.c_min").unwrap_or(0);
+
+    Some(
+        pages
+            .saturating_mul(sysctl(c"hw.pagesize")?)
+            .saturating_add(arc.saturating_sub(arc_min)),
+    )
+}
+
+/// Read a 32 or 64 bit integer
+fn sysctl(name: &CStr) -> Option<u64> {
+    let mut buf = [0_u8; 8];
+    let mut len = buf.len();
+    // SAFETY: `buf` is valid for writes of `len` bytes, and nothing is set.
+    let ret = unsafe {
+        libc::sysctlbyname(
+            name.as_ptr(),
+            buf.as_mut_ptr().cast::<c_void>(),
+            &mut len,
+            std::ptr::null(),
+            0,
+        )
+    };
+    match (ret, len) {
+        (0, 8) => Some(u64::from_ne_bytes(buf)),
+        (0, 4) => Some(u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]).into()),
+        _ => None,
+    }
+}
+
+fn limit_descriptors(dbus_fd: RawFd) -> Result<(), SandboxError> {
+    limit_descriptor(
+        "D-Bus socket",
+        dbus_fd,
+        &[
+            libc::CAP_READ,
+            libc::CAP_WRITE,
+            libc::CAP_FCNTL,
+            libc::CAP_FSTAT,
+            libc::CAP_GETPEERNAME,
+            libc::CAP_GETSOCKNAME,
+            libc::CAP_GETSOCKOPT,
+            libc::CAP_SHUTDOWN,
+            libc::CAP_EVENT,
+        ],
+    )?;
+    limit_descriptor("stdin", libc::STDIN_FILENO, &[libc::CAP_FSTAT])?;
+    for (step, fd) in [
+        ("stdout", libc::STDOUT_FILENO),
+        ("stderr", libc::STDERR_FILENO),
+    ] {
+        limit_descriptor(step, fd, &[libc::CAP_WRITE, libc::CAP_FSTAT])?;
+    }
+    Ok(())
+}
+
+/// Allow only the given capabilities, and no ioctl(2), for a descriptor
+pub fn limit_descriptor(
+    step: &'static str,
+    fd: RawFd,
+    allowed: &[u64],
+) -> Result<(), SandboxError> {
+    // SAFETY: cap_rights_t is plain data that __cap_rights_init() initializes.
+    // Each variadic list ends with the 0 that these functions expect.
+    let ret = unsafe {
+        let mut rights: libc::cap_rights_t = std::mem::zeroed();
+        libc::__cap_rights_init(libc::CAP_RIGHTS_VERSION, &mut rights, 0_u64);
+        for right in allowed {
+            libc::__cap_rights_set(&mut rights, *right, 0_u64);
+        }
+        libc::cap_rights_limit(fd, &rights)
+    };
+    check(step, ret)?;
+    // SAFETY: No commands are passed, which denies every ioctl(2).
+    check(step, unsafe {
+        libc::cap_ioctls_limit(fd, std::ptr::null(), 0)
+    })
+}
