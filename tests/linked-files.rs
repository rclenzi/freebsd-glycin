//! Check which files an SVG can link to through the sandboxed loader.
//!
//! usage: linked-files PICTURE.png WORK_DIR

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::Path;

use gdk4::gio;
use gdk4::prelude::*;

/// Name of the case, link used in the SVG, and if the picture has to be visible
const CASES: &[(&str, &str, bool)] = &[
    ("same directory", "inside.png", true),
    ("subdirectory", "sub/inside.png", true),
    ("symlink to subdirectory", "link-inside.png", true),
    ("parent", "../outside.png", false),
    ("absolute path", "file://@DIR@/outside.png", false),
    ("absolute path of a sibling", "file://@DIR@/base-sibling/inside.png", false),
    ("symlink to parent", "link-outside.png", false),
    ("symlink with absolute target", "link-absolute.png", false),
    ("via symlinked directory", "link-parent/outside.png", false),
    ("missing file", "missing.png", false),
];

fn pixels(path: &Path, expose: bool) -> Result<Vec<u8>, String> {
    async_io::block_on(async {
        let mut loader = glycin_core::Loader::new(gio::File::for_path(path));
        loader.use_expose_base_dir(expose);
        let mut image = loader.load().await.map_err(|x| format!("{x:?}"))?;
        let texture = image.next_frame().await.map_err(|x| format!("{x:?}"))?.texture();
        let stride = texture.width() as usize * 4;
        let mut data = vec![0; stride * texture.height() as usize];
        texture.download(&mut data, stride);
        Ok(data)
    })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let picture = Path::new(&args[1]);
    let work = fs::canonicalize(&args[2]).unwrap();
    let base = work.join("base");

    for dir in ["base/sub", "base-sibling"] {
        fs::create_dir_all(work.join(dir)).unwrap();
        fs::copy(picture, work.join(dir).join("inside.png")).unwrap();
    }
    fs::copy(picture, base.join("inside.png")).unwrap();
    fs::copy(picture, work.join("outside.png")).unwrap();
    symlink("sub/inside.png", base.join("link-inside.png")).unwrap();
    symlink("../outside.png", base.join("link-outside.png")).unwrap();
    symlink(work.join("outside.png"), base.join("link-absolute.png")).unwrap();
    symlink("..", base.join("link-parent")).unwrap();

    let expected = pixels(picture, false).unwrap();
    let mut failed = 0;
    let mut check = |name: &str, base: &Path, link: &str, expose: bool, visible: bool| {
        let link = link.replace("@DIR@", work.to_str().unwrap());
        let svg = base.join("case.svg");
        fs::write(
            &svg,
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 600 400"><image width="600" height="400" xlink:href="{link}"/></svg>"#
            ),
        )
        .unwrap();
        // The average difference per byte, which is large if nothing is drawn
        let result = pixels(&svg, expose).map(|data| {
            let sum: u64 = data.iter().zip(&expected).map(|(a, b)| u64::from(a.abs_diff(*b))).sum();
            data.len() == expected.len() && (sum as f64 / data.len() as f64) < 3.1
        });
        if result == Ok(visible) {
            println!("ok      {name}: {}", if visible { "visible" } else { "not visible" });
        } else {
            println!("FAILED  {name}: expected visible = {visible}, got {result:?}");
            failed += 1;
        }
    };

    for (name, link, visible) in CASES {
        check(name, &base, link, true, *visible);
    }
    check("directory not exposed by the application", &base, "inside.png", false, false);

    // Paths are arbitrary bytes. Latin-1 names are common on old file systems.
    let special = work.join("a é #%20");
    let latin1 = work.join(OsStr::from_bytes(b"caf\xe9"));
    for dir in [&special, &latin1] {
        fs::create_dir(dir).unwrap();
        fs::copy(picture, dir.join("inside.png")).unwrap();
    }
    check("directory with spaces and UTF-8", &special, "inside.png", true, true);
    check("directory that is not UTF-8, not exposed", &latin1, "inside.png", false, false);

    // glycin 2.2.6 can't send such a path via D-Bus, on any platform and also
    // without sandbox. At least, it must not crash the loader.
    match pixels(&latin1.join("case.svg"), true) {
        Ok(_) => println!("ok      directory that is not UTF-8, exposed: fixed by upstream"),
        Err(err) if err.contains("path contains invalid UTF-8 characters") => {
            println!("ok      directory that is not UTF-8, exposed: known error of upstream")
        }
        Err(err) => {
            println!("FAILED  directory that is not UTF-8, exposed: {err}");
            failed += 1;
        }
    }
    println!("linked files: {failed} failed");
    std::process::exit(i32::from(failed > 0));
}
