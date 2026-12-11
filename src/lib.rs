//! wc — print newline, word, and byte counts.
#![forbid(unsafe_code)]

use std::fs::File;
use std::io::{self, Read};

/// Which counts to print.
#[derive(Debug, Default, Clone, Copy)]
pub struct WcOpts {
    pub lines: bool,
    pub words: bool,
    pub chars: bool,    // -m
    pub bytes: bool,    // -c
    pub max_line: bool, // -L
}

/// Counts for a byte buffer.
#[derive(Debug, Default, Clone, Copy)]
pub struct Counts {
    pub lines: u64,
    pub words: u64,
    pub chars: u64,
    pub bytes: u64,
    pub max_line: u64,
}

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// Count stats over bytes. `chars` counts UTF-8 scalar values when valid,
/// falling back to byte count per invalid sequence (locale=C approximation
/// counts bytes; we count chars for -m which matches UTF-8 locales).
pub fn count(data: &[u8]) -> Counts {
    let mut c = Counts {
        bytes: data.len() as u64,
        chars: String::from_utf8_lossy(data).chars().count() as u64,
        ..Default::default()
    };
    let mut in_word = false;
    let mut line_len = 0u64;
    for &b in data {
        if b == b'\n' {
            c.lines += 1;
            if line_len > c.max_line {
                c.max_line = line_len;
            }
            line_len = 0;
        } else {
            line_len += 1;
        }
        if is_space(b) {
            in_word = false;
        } else if !in_word {
            in_word = true;
            c.words += 1;
        }
    }
    if line_len > c.max_line {
        c.max_line = line_len;
    }
    c
}

/// Count from a reader.
pub fn count_reader<R: Read>(mut r: R) -> io::Result<Counts> {
    let mut data = Vec::new();
    r.read_to_end(&mut data)?;
    Ok(count(&data))
}

pub fn count_file(path: &str) -> io::Result<Counts> {
    count_reader(File::open(path)?)
}
