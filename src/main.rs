#![forbid(unsafe_code)]
use sigmaos_wc::{count_file, count_reader, Counts, WcOpts};
use std::env;
use std::fs::File;
use std::io::{self, Write};
use std::process::ExitCode;

fn print_counts(c: &Counts, o: &WcOpts, name: Option<&str>, width: usize) {
    let mut parts: Vec<String> = Vec::new();
    if o.lines {
        parts.push(format!("{:>width$}", c.lines, width = width));
    }
    if o.words {
        parts.push(format!("{:>width$}", c.words, width = width));
    }
    if o.chars {
        parts.push(format!("{:>width$}", c.chars, width = width));
    }
    if o.bytes {
        parts.push(format!("{:>width$}", c.bytes, width = width));
    }
    if o.max_line {
        parts.push(format!("{:>width$}", c.max_line, width = width));
    }
    if let Some(n) = name {
        parts.push(n.to_string());
    }
    println!("{}", parts.join(" "));
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "--version") {
        println!("Usage: wc [OPTION]... [FILE]...\n\nPrint newline, word, and byte counts for each FILE.\n\n  -c, --bytes      print the byte counts\n  -m, --chars      print the character counts\n  -l, --lines      print the newline counts\n  -L, --max-line-length  print the maximum display width\n  -w, --words      print the word counts\n      --help        display this help and exit\n      --version     output version information and exit");
        return ExitCode::SUCCESS;
    }
    let mut o = WcOpts::default();
    let mut any = false;
    let mut files: Vec<String> = Vec::new();
    for a in &args {
        match a.as_str() {
            "-c" | "--bytes" => {
                o.bytes = true;
                any = true;
            }
            "-m" | "--chars" => {
                o.chars = true;
                any = true;
            }
            "-l" | "--lines" => {
                o.lines = true;
                any = true;
            }
            "-L" | "--max-line-length" => {
                o.max_line = true;
                any = true;
            }
            "-w" | "--words" => {
                o.words = true;
                any = true;
            }
            s if s.starts_with('-') && s.len() > 1 => {
                let mut ok = true;
                for ch in s[1..].chars() {
                    match ch {
                        'c' => {
                            o.bytes = true;
                            any = true;
                        }
                        'm' => {
                            o.chars = true;
                            any = true;
                        }
                        'l' => {
                            o.lines = true;
                            any = true;
                        }
                        'L' => {
                            o.max_line = true;
                            any = true;
                        }
                        'w' => {
                            o.words = true;
                            any = true;
                        }
                        _ => ok = false,
                    }
                }
                if !ok {
                    eprintln!("wc: invalid option -- '{}'", &s[1..2]);
                    eprintln!("Try 'wc --help' for more information.");
                    return ExitCode::from(1);
                }
            }
            _ => files.push(a.clone()),
        }
    }
    if !any {
        o = WcOpts {
            lines: true,
            words: true,
            bytes: true,
            ..Default::default()
        };
    }
    let mut status = ExitCode::SUCCESS;
    if files.is_empty() {
        match count_reader(io::stdin().lock()) {
            Ok(c) => print_counts(&c, &o, None, 7),
            Err(e) => {
                eprintln!("wc: {e}");
                status = ExitCode::from(1);
            }
        }
        return status;
    }
    let mut total = Counts::default();
    let mut totals = Vec::new();
    for f in &files {
        if f == "-" {
            match count_reader(io::stdin().lock()) {
                Ok(c) => {
                    print_counts(&c, &o, Some("-"), 7);
                    totals.push(c);
                }
                Err(e) => {
                    let _ = writeln!(io::stderr(), "wc: {e}");
                    status = ExitCode::from(1);
                }
            }
            continue;
        }
        match count_file(f) {
            Ok(c) => {
                print_counts(&c, &o, Some(f), 7);
                totals.push(c);
            }
            Err(e) => {
                let _ = writeln!(io::stderr(), "wc: {f}: {e}");
                status = ExitCode::from(1);
            }
        }
    }
    if totals.len() > 1 {
        for t in &totals {
            total.lines += t.lines;
            total.words += t.words;
            total.chars += t.chars;
            total.bytes += t.bytes;
            if t.max_line > total.max_line {
                total.max_line = t.max_line;
            }
        }
        print_counts(&total, &o, Some("total"), 7);
    }
    status
}
