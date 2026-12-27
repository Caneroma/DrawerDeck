//! Writes the fake `gh` of the GitHub tests. Test code only.

use std::path::Path;

/// Writes an executable program through a shell, so that this process never holds it open for
/// writing: a fork of another test that ran meanwhile would keep the file busy, and running it
/// would fail with "text file busy". The shell holds the file, and it is gone when it ends.
#[cfg(unix)]
pub fn write_program(path: &Path, text: &str) {
    use std::io::Write;
    let mut shell = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg("cat > \"$1\" && chmod 755 \"$1\"")
        .arg("sh")
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("sh starts");
    shell
        .stdin
        .take()
        .expect("stdin")
        .write_all(text.as_bytes())
        .expect("written");
    assert!(
        shell.wait().expect("sh ends").success(),
        "the program is written"
    );
}
