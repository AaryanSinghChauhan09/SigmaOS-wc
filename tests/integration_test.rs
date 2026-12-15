use pretty_assertions::assert_eq;
use sigmaos_wc::{count_file, Counts, WcOpts};
use std::io::Cursor;

fn opts() -> WcOpts {
    WcOpts {
        lines: true,
        words: true,
        chars: false,
        bytes: true,
        max_line: true,
    }
}

fn count(data: &[u8]) -> Counts {
    count_file(Cursor::new(data), &opts(), false, false).unwrap()
}

#[test]
fn basic_counts() {
    let c = count(b"hello world\nfoo bar\n");
    assert_eq!(c.lines, 2);
    assert_eq!(c.words, 4);
    assert_eq!(c.bytes, 20);
}

#[test]
fn max_line() {
    let c = count(b"short\na much longer line\nx\n");
    assert_eq!(c.linelength, 18);
}

#[test]
fn empty() {
    let c = count(b"");
    assert_eq!(c.lines, 0);
    assert_eq!(c.words, 0);
    assert_eq!(c.bytes, 0);
}

#[test]
fn words_and_whitespace() {
    let c = count(b"  a\tb\n\nc  d\r\ne\x0bf\x0cg\n");
    assert_eq!(c.words, 7);
    assert_eq!(c.lines, 4);
}

#[test]
fn no_trailing_newline() {
    let c = count(b"one two");
    assert_eq!(c.lines, 0);
    assert_eq!(c.words, 2);
}

// ---------------------------------------------------------------------------
// Binary-level differential tests vs GNU wc
// ---------------------------------------------------------------------------

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn wc_shim_dir(gnu: bool) -> PathBuf {
    static OURS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    static GNU: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let slot = if gnu { &GNU } else { &OURS };
    slot.get_or_init(|| {
        let tag = if gnu { "gnu" } else { "sigmaos" };
        let dir =
            std::env::temp_dir().join(format!("sigmaos-wc-{tag}-shim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let link = dir.join("wc");
        let _ = std::fs::remove_file(&link);
        let target = if gnu {
            "/usr/bin/wc"
        } else {
            env!("CARGO_BIN_EXE_wc")
        };
        std::os::unix::fs::symlink(target, &link).unwrap();
        dir
    })
    .clone()
}

fn run_wc(shim: &Path, args: &[&str], input: &[u8]) -> (Option<i32>, Vec<u8>, Vec<u8>) {
    let mut child = Command::new("wc")
        .args(args)
        .current_dir("/tmp")
        .env("PATH", format!("{}:/usr/bin:/bin", shim.display()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    (out.status.code(), out.stdout, out.stderr)
}

fn fixture(name: &str, data: &[u8]) -> String {
    let p = std::env::temp_dir().join(format!("sigmaos-wc-test-{}", name));
    std::fs::write(&p, data).unwrap();
    p.to_string_lossy().into_owned()
}

#[test]
fn gnu_differential_matrix() {
    let f1 = fixture("a.txt", b"hello world\nfoo bar\n");
    let f2 = fixture("b.bin", &[0u8, 1, 2, b'\n', 0xff, 0xfe, b'x', b'\n']);
    let utf8 = fixture("u.txt", "héllo wörld\n界 界\n".as_bytes());
    let cases: Vec<Vec<String>> = vec![
        vec![],
        vec!["-c".into()],
        vec!["-l".into()],
        vec!["-w".into()],
        vec!["-m".into()],
        vec!["-L".into()],
        vec!["-lwmcL".into()],
        vec!["--debug".into(), "-l".into()],
        vec![f1.clone()],
        vec![f1.clone(), f2.clone()],
        vec!["-lL".into(), f1.clone(), f2.clone()],
        vec!["--total=always".into(), "-w".into(), f1.clone(), f2.clone()],
        vec!["--total=only".into(), "-l".into(), f1.clone(), f2.clone()],
        vec!["--total=never".into(), f1.clone(), f2.clone()],
        vec!["-m".into(), utf8.clone()],
        vec!["-L".into(), utf8.clone()],
        vec!["-w".into(), utf8.clone()],
        vec!["/nonexistent-wc-test".into(), f1.clone()],
        vec!["/tmp".into(), f1.clone()],
    ];
    for args in cases {
        let argrefs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let gnu = run_wc(&wc_shim_dir(true), &argrefs, b"");
        let ours = run_wc(&wc_shim_dir(false), &argrefs, b"");
        assert_eq!(
            (gnu.0, &gnu.1, &gnu.2),
            (ours.0, &ours.1, &ours.2),
            "mismatch for args {:?}",
            argrefs
        );
    }
}

#[test]
fn gnu_differential_stdin() {
    for args in [vec![], vec!["-l"], vec!["-lwmcL"], vec!["-m"], vec!["-L"]] {
        let gnu = run_wc(&wc_shim_dir(true), &args, "a b c\n\nxy\n".as_bytes());
        let ours = run_wc(&wc_shim_dir(false), &args, "a b c\n\nxy\n".as_bytes());
        assert_eq!(
            (gnu.0, &gnu.1, &gnu.2),
            (ours.0, &ours.1, &ours.2),
            "args {:?}",
            args
        );
    }
}

#[test]
fn gnu_differential_invalid_utf8() {
    // Invalid UTF-8 sequences: glibc mbrtowc consumes one byte per error.
    let data: &[u8] = &[0xf4, 0xb9, 0x95, 0xb7, b' ', 0xff, 0x4a, 0xfe, 0x80];
    for args in [vec!["-m"], vec!["-L"], vec!["-w"], vec!["-lwmL"]] {
        let gnu = run_wc(&wc_shim_dir(true), &args, data);
        let ours = run_wc(&wc_shim_dir(false), &args, data);
        assert_eq!(
            (gnu.0, &gnu.1, &gnu.2),
            (ours.0, &ours.1, &ours.2),
            "args {:?}",
            args
        );
    }
}

#[test]
fn gnu_differential_files0_from() {
    let f = fixture(
        "list0",
        b"/tmp/sigmaos-wc-test-a.txt\0/tmp/sigmaos-wc-test-b.bin\0",
    );
    let f_unterm = fixture(
        "list1",
        b"/tmp/sigmaos-wc-test-a.txt\0/tmp/sigmaos-wc-test-b.bin",
    );
    let f_emptyname = fixture("list2", b"/tmp/sigmaos-wc-test-a.txt\0\0x\0");
    for src in [&f, &f_unterm, &f_emptyname] {
        let args = ["--files0-from".to_string(), src.clone(), "-l".to_string()];
        let argrefs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let gnu = run_wc(&wc_shim_dir(true), &argrefs, b"");
        let ours = run_wc(&wc_shim_dir(false), &argrefs, b"");
        assert_eq!(
            (gnu.0, &gnu.1, &gnu.2),
            (ours.0, &ours.1, &ours.2),
            "files0-from {:?}",
            src
        );
    }
}

#[test]
fn gnu_differential_errors() {
    for args in [
        vec!["--help"],
        vec!["--version"],
        vec!["--bogus"],
        vec!["--total=bogus", "-l"],
        vec!["--files0-from=/nonexistent-wc-test"],
        vec!["--files0-from=-", "extra"],
    ] {
        let gnu = run_wc(&wc_shim_dir(true), &args, b"");
        let ours = run_wc(&wc_shim_dir(false), &args, b"");
        assert_eq!(
            (gnu.0, &gnu.1, &gnu.2),
            (ours.0, &ours.1, &ours.2),
            "args {:?}",
            args
        );
    }
}
