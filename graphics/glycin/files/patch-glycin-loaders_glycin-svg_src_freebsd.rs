Read-only access to fonts and linked files for librsvg in capability mode.

--- glycin-loaders/glycin-svg/src/freebsd.rs.orig	2026-12-28 13:50:20 UTC
+++ glycin-loaders/glycin-svg/src/freebsd.rs
@@ -0,0 +1,269 @@
+//! File access for librsvg inside of capability mode.
+//!
+//! Text needs font files, and an SVG can link to files next to it. The libraries
+//! open both by path, which capability mode forbids. Therefore the directories
+//! are opened before the sandbox is entered, and the path based functions below
+//! take precedence over the ones in libc, for this executable and all libraries
+//! it uses. They look up paths relative to those directories. The kernel makes
+//! sure that a lookup can't leave them, and that nothing can be written.
+
+use std::ffi::{CStr, CString, OsStr, OsString, c_char, c_int, c_void};
+use std::io;
+use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
+use std::os::unix::ffi::{OsStrExt, OsStringExt};
+use std::sync::OnceLock;
+
+use gio::glib;
+use glycin_utils::capsicum::{self, libc};
+
+/// The variant of fstatat(2) with 64 bit inodes, as used by stat(2) in libc
+const SYS_FSTATAT: c_int = 552;
+
+struct Directory {
+    path: Vec<u8>,
+    fd: OwnedFd,
+}
+
+static DIRECTORIES: OnceLock<Vec<Directory>> = OnceLock::new();
+
+#[link(name = "fontconfig")]
+unsafe extern "C" {
+    fn FcInit() -> c_int;
+    fn FcConfigSetRescanInterval(config: *mut c_void, interval: c_int) -> c_int;
+    fn FcConfigGetFontDirs(config: *mut c_void) -> *mut c_void;
+    fn FcStrListNext(list: *mut c_void) -> *mut c_char;
+    fn FcStrListDone(list: *mut c_void);
+}
+
+/// Has to be called before the sandbox is entered, and before any other thread
+/// is started.
+pub fn prepare() {
+    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
+    if args.iter().any(|x| x == "--no-sandbox") {
+        return;
+    }
+
+    let linked = args
+        .windows(2)
+        // Would expose all files
+        .filter(|x| x[0] == "--ro-dir" && x[1] != "/")
+        .map(|x| x[1].clone());
+
+    // The type of linked files is determined with this database. It has to be
+    // loaded now, and gets checked for changes later.
+    let _ = gio::content_type_guess(Some("image.png"), None::<&[u8]>);
+    let mime = std::iter::once(glib::user_data_dir())
+        .chain(glib::system_data_dirs())
+        .map(|x| x.join("mime").into_os_string());
+
+    let directories = linked
+        .chain(font_directories())
+        .chain(mime)
+        .filter_map(|path| match Directory::open(&path) {
+            Ok(directory) => Some(directory),
+            // Most of the configured directories usually don't exist
+            Err(err) if err.kind() == io::ErrorKind::NotFound => None,
+            Err(err) => {
+                // Not having access is always safe
+                eprintln!("glycin sandbox: Not exposing {path:?}: {err}");
+                None
+            }
+        })
+        .collect();
+
+    let _ = DIRECTORIES.set(directories);
+}
+
+/// Load the fontconfig configuration and return all directories with fonts
+fn font_directories() -> Vec<OsString> {
+    let mut directories = Vec::new();
+    // SAFETY: NULL stands for the current configuration, which FcInit() creates.
+    // The strings are valid until FcStrListDone() is called.
+    unsafe {
+        if FcInit() == 0 {
+            eprintln!("glycin sandbox: Fontconfig is not available");
+            return directories;
+        }
+        // Changes can't be picked up later
+        FcConfigSetRescanInterval(std::ptr::null_mut(), 0);
+        let list = FcConfigGetFontDirs(std::ptr::null_mut());
+        if list.is_null() {
+            return directories;
+        }
+        loop {
+            let path = FcStrListNext(list);
+            if path.is_null() {
+                break;
+            }
+            directories.push(OsString::from_vec(CStr::from_ptr(path).to_bytes().to_vec()));
+        }
+        FcStrListDone(list);
+    }
+    directories
+}
+
+impl Directory {
+    fn open(path: &OsStr) -> io::Result<Self> {
+        let c_path = CString::new(path.as_bytes())?;
+        // SAFETY: `c_path` is a valid string, and the new descriptor is owned here.
+        let fd = unsafe {
+            let fd = libc::openat(
+                libc::AT_FDCWD,
+                c_path.as_ptr(),
+                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
+            );
+            if fd == -1 {
+                return Err(io::Error::last_os_error());
+            }
+            OwnedFd::from_raw_fd(fd)
+        };
+        // Files that are opened via the directory inherit these rights
+        capsicum::limit_descriptor(
+            "read-only directory",
+            fd.as_raw_fd(),
+            &[
+                libc::CAP_LOOKUP,
+                libc::CAP_READ,
+                libc::CAP_SEEK,
+                libc::CAP_MMAP_R,
+                libc::CAP_FSTAT,
+            ],
+        )
+        .map_err(io::Error::other)?;
+
+        let mut path = path.as_bytes().to_vec();
+        while path.len() > 1 && path.ends_with(b"/") {
+            path.pop();
+        }
+        Ok(Self { path, fd })
+    }
+
+    /// Returns `path` relative to this directory if it is inside of it
+    fn relative<'a>(&self, path: &'a CStr) -> Option<&'a CStr> {
+        let bytes = path.to_bytes();
+        let rest = bytes.strip_prefix(self.path.as_slice())?;
+        if rest.is_empty() {
+            return Some(c".");
+        }
+        let slashes = rest.iter().take_while(|x| **x == b'/').count();
+        if slashes == 0 {
+            return None;
+        }
+        if slashes == rest.len() {
+            return Some(c".");
+        }
+        CStr::from_bytes_with_nul(&path.to_bytes_with_nul()[bytes.len() - rest.len() + slashes..])
+            .ok()
+    }
+}
+
+/// Find the most specific directory that contains `path`
+///
+/// # Safety
+///
+/// `path` must be NULL or a valid string.
+unsafe fn lookup<'a>(path: *const c_char) -> Option<(RawFd, &'a CStr)> {
+    if path.is_null() {
+        return None;
+    }
+    // SAFETY: Guaranteed by the caller.
+    let path = unsafe { CStr::from_ptr(path) };
+    DIRECTORIES
+        .get()?
+        .iter()
+        .filter_map(|x| Some((x.path.len(), x.fd.as_raw_fd(), x.relative(path)?)))
+        .max_by_key(|x| x.0)
+        .map(|(_, fd, relative)| (fd, relative))
+}
+
+/// open(2)
+#[unsafe(no_mangle)]
+unsafe extern "C" fn open(path: *const c_char, flags: c_int, mut args: ...) -> c_int {
+    // SAFETY: Same requirements as for open(2). The mode is only passed, and only
+    // has a meaning, if a file may be created.
+    unsafe {
+        let mode: c_int = if flags & libc::O_CREAT != 0 {
+            args.next_arg()
+        } else {
+            0
+        };
+        match lookup(path) {
+            Some((fd, relative)) => libc::openat(fd, relative.as_ptr(), flags, mode),
+            None => libc::openat(libc::AT_FDCWD, path, flags, mode),
+        }
+    }
+}
+
+/// stat(2)
+#[unsafe(no_mangle)]
+unsafe extern "C" fn stat(path: *const c_char, buf: *mut c_void) -> c_int {
+    // SAFETY: Same requirements as for stat(2).
+    unsafe {
+        let (fd, path) = match lookup(path) {
+            Some((fd, relative)) => (fd, relative.as_ptr()),
+            None => (libc::AT_FDCWD, path),
+        };
+        libc::syscall(SYS_FSTATAT, fd, path, buf, 0 as c_int) as c_int
+    }
+}
+
+/// access(2)
+#[unsafe(no_mangle)]
+unsafe extern "C" fn access(path: *const c_char, mode: c_int) -> c_int {
+    // SAFETY: Same requirements as for access(2).
+    unsafe {
+        match lookup(path) {
+            Some((fd, relative)) => libc::faccessat(fd, relative.as_ptr(), mode, 0),
+            None => libc::faccessat(libc::AT_FDCWD, path, mode, 0),
+        }
+    }
+}
+
+/// realpath(3)
+///
+/// Inside of the exposed directories, symbolic links are not resolved. Callers
+/// use the result to check if a path is allowed. That is safe, because following
+/// a link that leaves the directory fails when the file is opened.
+#[unsafe(no_mangle)]
+unsafe extern "C" fn realpath(path: *const c_char, resolved: *mut c_char) -> *mut c_char {
+    type Realpath = unsafe extern "C" fn(*const c_char, *mut c_char) -> *mut c_char;
+
+    // SAFETY: Same requirements as for realpath(3). `resolved` is NULL or has
+    // space for PATH_MAX bytes.
+    unsafe {
+        let Some((fd, relative)) = lookup(path) else {
+            let next = libc::dlsym(libc::RTLD_NEXT, c"realpath".as_ptr());
+            if next.is_null() {
+                return fail(libc::ENOSYS);
+            }
+            return std::mem::transmute::<*mut c_void, Realpath>(next)(path, resolved);
+        };
+
+        let full = CStr::from_ptr(path);
+        let not_canonical = relative != c"."
+            && relative
+                .to_bytes()
+                .split(|x| *x == b'/')
+                .any(|x| matches!(x, b"" | b"." | b".."));
+        if not_canonical {
+            return fail(libc::EACCES);
+        }
+        if full.count_bytes() >= libc::PATH_MAX as usize {
+            return fail(libc::ENAMETOOLONG);
+        }
+        if libc::faccessat(fd, relative.as_ptr(), libc::F_OK, 0) == -1 {
+            return std::ptr::null_mut();
+        }
+        if resolved.is_null() {
+            libc::strdup(path)
+        } else {
+            libc::strcpy(resolved, path)
+        }
+    }
+}
+
+fn fail(errno: c_int) -> *mut c_char {
+    // SAFETY: The location of errno is always valid.
+    unsafe { *libc::__error() = errno };
+    std::ptr::null_mut()
+}
