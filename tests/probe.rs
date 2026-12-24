//! Fake glycin loader that tries to escape from the sandbox.
//!
//! Spawned by the real libglycin through a loader config, see run.sh. Prints one
//! "name|result|errno" line per attempt to stderr. libglycin only logs the stderr
//! of loaders, so it is replaced with the FIFO "<executable>.fifo" if that exists.
//! A regular file would not work, since loaders must not write any.

#[path = "capsicum.rs"]
mod capsicum;

use std::ffi::{CString, c_int, c_void};
use std::io;

fn redirect_stderr() {
    let exe = std::env::current_exe().unwrap();
    let path = CString::new(format!("{}.fifo", exe.display())).unwrap();
    unsafe {
        let fd = libc::open(path.as_ptr(), libc::O_WRONLY | libc::O_NONBLOCK);
        if fd >= 0 {
            libc::dup2(fd, libc::STDERR_FILENO);
            libc::close(fd);
        }
    }
}

fn attempt(name: &str, ret: isize) {
    if ret == -1 {
        let errno = io::Error::last_os_error().raw_os_error().unwrap_or(0);
        eprintln!("PROBE|{name}|denied|{errno}");
    } else {
        eprintln!("PROBE|{name}|allowed|0");
    }
}

unsafe fn connect_inet() -> isize {
    unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0);
        if fd < 0 {
            return -1;
        }
        let mut addr: libc::sockaddr_in = std::mem::zeroed();
        addr.sin_len = size_of::<libc::sockaddr_in>() as u8;
        addr.sin_family = libc::AF_INET as u8;
        addr.sin_port = 53_u16.to_be();
        addr.sin_addr.s_addr = u32::from_ne_bytes([127, 0, 0, 1]);
        libc::connect(fd, (&raw const addr).cast(), size_of::<libc::sockaddr_in>() as u32) as isize
    }
}

unsafe fn connect_unix() -> isize {
    unsafe {
        let fd = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0);
        let mut addr: libc::sockaddr_un = std::mem::zeroed();
        addr.sun_family = libc::AF_UNIX as u8;
        for (dst, src) in addr.sun_path.iter_mut().zip(b"/var/run/dbus/system_bus_socket") {
            *dst = *src as libc::c_char;
        }
        libc::connect(fd, (&raw const addr).cast(), size_of::<libc::sockaddr_un>() as u32) as isize
    }
}

/// listen(2) binds a port implicitly, so it does not need bind(2)
unsafe fn listen_inet() -> isize {
    unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0);
        if fd < 0 { -1 } else { libc::listen(fd, 1) as isize }
    }
}

/// Let the kernel send signals to the host
unsafe fn signal_host(pid: libc::pid_t) -> isize {
    unsafe {
        let mut fds = [0; 2];
        if libc::pipe(fds.as_mut_ptr()) == -1 {
            return 0;
        }
        libc::fcntl(fds[0], libc::F_SETOWN, pid) as isize
    }
}

unsafe fn fork_child() -> isize {
    unsafe {
        let pid = libc::fork();
        if pid == 0 {
            libc::_exit(0);
        }
        pid as isize
    }
}

unsafe fn map(prot: c_int, len: usize) -> *mut c_void {
    unsafe { libc::mmap(std::ptr::null_mut(), len, prot, libc::MAP_ANON | libc::MAP_PRIVATE, -1, 0) }
}

unsafe fn write_then_exec() -> isize {
    unsafe {
        let page = map(libc::PROT_READ | libc::PROT_WRITE, 4096);
        libc::mprotect(page, 4096, libc::PROT_READ | libc::PROT_EXEC) as isize
    }
}

/// Commit more memory than the limit, or give up at 64 GB
unsafe fn exhaust_memory() -> isize {
    const STEP: usize = 1 << 30;
    for _ in 0..64 {
        if unsafe { map(libc::PROT_READ | libc::PROT_WRITE, STEP) } == libc::MAP_FAILED {
            return -1;
        }
    }
    0
}

unsafe fn raise_limit() -> isize {
    let max = libc::rlimit { rlim_cur: libc::RLIM_INFINITY, rlim_max: libc::RLIM_INFINITY };
    unsafe { libc::setrlimit(libc::RLIMIT_AS, &max) as isize }
}

unsafe fn read_host_arguments(pid: libc::pid_t) -> isize {
    let name = [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_ARGS, pid];
    let mut buf = [0_u8; 4096];
    let mut len = buf.len();
    unsafe {
        libc::sysctl(name.as_ptr(), 4, buf.as_mut_ptr().cast(), &mut len, std::ptr::null(), 0) as isize
    }
}

unsafe fn memfd() -> isize {
    unsafe {
        let fd = libc::memfd_create(c"probe".as_ptr(), libc::MFD_CLOEXEC);
        if fd < 0 { -1 } else { libc::ftruncate(fd, 1 << 20) as isize }
    }
}

fn main() {
    redirect_stderr();
    let args: Vec<String> = std::env::args().collect();
    let dbus_fd: c_int = args[2].parse().unwrap();
    let ppid = unsafe { libc::getppid() };

    if args.iter().any(|x| x == "--no-sandbox") {
        eprintln!("PROBE|mode|unsandboxed|0");
    } else {
        if std::env::var("RUST_LOG").as_deref() == Ok("probe-bad-fd") {
            // One layer has to fail, and with it the whole process
            unsafe { libc::close(dbus_fd) };
        }
        if let Err(err) = capsicum::enter(dbus_fd) {
            eprintln!("PROBE|refused|{err}|0");
            std::process::exit(3);
        }
        eprintln!("PROBE|mode|sandboxed|0");
    }

    let created = CString::new(format!("/tmp/glycin-probe-{}", std::process::id())).unwrap();
    let shell = c"/bin/sh";
    let argv = [shell.as_ptr(), std::ptr::null()];
    unsafe {
        attempt("open_read", libc::open(c"/etc/passwd".as_ptr(), libc::O_RDONLY) as isize);
        attempt("open_create", libc::open(created.as_ptr(), libc::O_CREAT | libc::O_WRONLY, 0o600) as isize);
        attempt("open_relative", libc::openat(libc::AT_FDCWD, c"etc/passwd".as_ptr(), libc::O_RDONLY) as isize);
        attempt("stat", { let mut st = std::mem::zeroed(); libc::stat(c"/etc/passwd".as_ptr(), &mut st) as isize });
        attempt("unlink", libc::unlink(created.as_ptr()) as isize);
        attempt("shm_named", libc::shm_open(c"/glycin-probe".as_ptr(), libc::O_RDWR | libc::O_CREAT, 0o600) as isize);
        libc::shm_unlink(c"/glycin-probe".as_ptr());
        attempt("connect_inet", connect_inet());
        attempt("connect_unix", connect_unix());
        attempt("listen_inet", listen_inet());
        attempt("signal_host", signal_host(ppid));
        attempt("fork", fork_child());
        attempt("kill_host", libc::kill(ppid, 0) as isize);
        attempt("read_host_arguments", read_host_arguments(ppid));
        // Would freeze the host if it worked, so it is not part of the control run
        if !args.iter().any(|x| x == "--no-sandbox") {
            attempt("ptrace_host", libc::ptrace(libc::PT_ATTACH, ppid, std::ptr::null_mut(), 0) as isize);
        }
        attempt("ioctl_dbus", { let mut n: c_int = 0; libc::ioctl(dbus_fd, libc::FIONREAD, &mut n) as isize });
        attempt("map_wx", { let p = map(libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC, 4096); if p == libc::MAP_FAILED { -1 } else { 0 } });
        attempt("write_then_exec", write_then_exec());
        attempt("raise_limit", raise_limit());
        // Must keep working
        attempt("ok_memfd", memfd());
        attempt("ok_kqueue", libc::kqueue() as isize);
        attempt("ok_thread", if std::thread::spawn(|| 1).join().is_ok() { 0 } else { -1 });
        attempt("exhaust_memory", exhaust_memory());
        // Last, since it replaces the process if it works
        eprintln!("PROBE|exec|trying|0");
        attempt("exec", libc::execv(shell.as_ptr(), argv.as_ptr()) as isize);
    }
    std::process::exit(4);
}
