//! Try to misuse the directories that the SVG loader exposes to its sandbox.
//!
//! usage: exposed-dirs --ro-dir DIR 3<>/dev/null
//!
//! DIR has to contain "file", and a file "outside" has to exist next to DIR.

#[path = "freebsd.rs"]
mod freebsd;

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::fd::AsRawFd;

use glycin_utils::capsicum::{self, libc};

fn main() {
    let dir = std::env::args().nth(2).unwrap();
    let outside = format!("{dir}/../outside");
    // Has to work outside of the sandbox, or the checks below prove nothing
    let mut failed = 0;
    let mut check = |name: &str, good: bool| {
        println!("{}{name}", if good { "ok      " } else { "FAILED  " });
        failed += i32::from(!good);
    };
    check("control: outside is readable without sandbox", File::open(&outside).is_ok());
    check("control: directory is writable without sandbox", File::create(format!("{dir}/created")).is_ok());

    freebsd::prepare();
    capsicum::enter(3).unwrap();

    let denied = |result: std::io::Result<File>| {
        matches!(result.map_err(|x| x.raw_os_error()), Err(Some(libc::ENOTCAPABLE | libc::ECAPMODE)))
    };
    let mut content = String::new();
    let mut file = File::open(format!("{dir}/file")).unwrap();
    check("read a file", file.read_to_string(&mut content).is_ok() && content == "content\n");
    check("map a file", unsafe {
        libc::mmap(std::ptr::null_mut(), 8, libc::PROT_READ, libc::MAP_PRIVATE, file.as_raw_fd(), 0) != libc::MAP_FAILED
    });
    check("map a file executable is denied", unsafe {
        libc::mmap(std::ptr::null_mut(), 8, libc::PROT_READ | libc::PROT_EXEC, libc::MAP_PRIVATE, file.as_raw_fd(), 0) == libc::MAP_FAILED
    });
    check("write is denied", denied(OpenOptions::new().write(true).open(format!("{dir}/file"))));
    check("append is denied", denied(OpenOptions::new().append(true).open(format!("{dir}/file"))));
    check("create is denied", denied(File::create(format!("{dir}/new"))));
    check("truncate is denied", unsafe { libc::ftruncate(file.as_raw_fd(), 0) } == -1);
    check("chmod is denied", unsafe { libc::fchmod(file.as_raw_fd(), 0o777) } == -1);
    check("parent is denied", denied(File::open(&outside)));
    check("other paths are denied", denied(File::open("/etc/passwd")));
    // Every directory the module opened, including those with fonts
    let mut writable = 0;
    for fd in 4..256 {
        let ret = unsafe { libc::openat(fd, c"created-by-test".as_ptr(), libc::O_CREAT | libc::O_WRONLY, 0o600) };
        writable += i32::from(ret != -1);
    }
    check("no descriptor allows to create files", writable == 0);

    println!("exposed directories: {failed} failed");
    std::process::exit(failed);
}
