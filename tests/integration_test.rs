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
