use pretty_assertions::assert_eq;
use sigmaos_wc::{count, count_reader, Counts, WcOpts};
use std::io::Cursor;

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
    assert_eq!(c.max_line, 18);
}

#[test]
fn empty() {
    let c = count(b"");
    assert_eq!(c.lines, 0);
    assert_eq!(c.words, 0);
    assert_eq!(c.bytes, 0);
}

#[test]
fn reader_matches() {
    let data = b"a b c".to_vec();
    let c = count_reader(Cursor::new(&data)).unwrap();
    assert_eq!(c.words, 3);
}
