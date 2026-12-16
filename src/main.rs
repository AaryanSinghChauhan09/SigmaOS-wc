//! SigmaOS wc — faithful port of GNU coreutils wc(1) CLI.
//!
//! getopt_long "clLmw" + long options, --files0-from, --total=WHEN,
//! fstatus-based number_width, quotef diagnostics.

#![forbid(unsafe_code)]

use sigmaos_wc::{count_reader_partial, is_utf8_locale, quoteaf, quotef, Counts, WcOpts};
use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::exit;

const PROGRAM_NAME: &str = "wc";

fn prog() -> Vec<u8> {
    // wc's program_name is argv[0] verbatim (gnulib set_program_name
    // keeps the invocation path).
    env::args_os()
        .next()
        .map(|a| a.as_bytes().to_vec())
        .unwrap_or_else(|| PROGRAM_NAME.as_bytes().to_vec())
}

fn diag(msg: &[u8]) {
    let mut e = io::stderr().lock();
    let _ = e.write_all(&prog());
    let _ = e.write_all(b": ");
    let _ = e.write_all(msg);
    let _ = e.write_all(b"\n");
}

fn try_help() -> Vec<u8> {
    let mut m = b"Try '".to_vec();
    m.extend_from_slice(&prog());
    m.extend_from_slice(b" --help' for more information.\n");
    m
}

fn opt_fail(msg: &[u8]) -> ! {
    diag(msg);
    let mut e = io::stderr().lock();
    let _ = e.write_all(&try_help());
    exit(1);
}

const HELP: &str = r#"Usage: PROG [OPTION]... [FILE]...
  or:  PROG [OPTION]... --files0-from=F
Print newline, word, and byte counts for each FILE, and a total line if
more than one FILE is specified.  A word is a non-zero-length sequence of
printable characters delimited by white space.

With no FILE, or when FILE is -, read standard input.

The options below may be used to select which counts are printed, always in
the following order: newline, word, character, byte, maximum line length.
  -c, --bytes            print the byte counts
  -m, --chars            print the character counts
  -l, --lines            print the newline counts
      --files0-from=F    read input from the files specified by
                           NUL-terminated names in file F;
                           If F is - then read names from standard input
  -L, --max-line-length  print the maximum display width
  -w, --words            print the word counts
      --total=WHEN       when to print a line with total counts;
                           WHEN can be: auto, always, only, never
      --help        display this help and exit
      --version     output version information and exit

GNU coreutils online help: <https://www.gnu.org/software/coreutils/>
Full documentation <https://www.gnu.org/software/coreutils/wc>
or available locally via: info '(coreutils) wc invocation'
"#;

const VERSION: &str = "wc (GNU coreutils) 9.4\n\
Copyright (C) 2023 Free Software Foundation, Inc.\n\
License GPLv3+: GNU GPL version 3 or later <https://gnu.org/licenses/gpl.html>.\n\
This is free software: you are free to change and redistribute it.\n\
There is NO WARRANTY, to the extent permitted by law.\n\
\n\
Written by Paul Rubin and David MacKenzie.\n";

fn help_text() -> String {
    with_translation_note_string(HELP.replace("PROG", &String::from_utf8_lossy(&prog())))
}

/// emit_ancillary_info translation-bugs note placement.
fn with_translation_note_string(mut s: String) -> String {
    if !sigmaos_wc::lc_messages_is_en() {
        if let Some(i) = s.find("\nFull documentation") {
            let tail = s.split_off(i + 1);
            s.push_str("Report any translation bugs to <https://translationproject.org/team/>\n");
            s.push_str(&tail);
        }
    }
    s
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TotalMode {
    Auto,
    Always,
    Only,
    Never,
}

struct Parsed {
    opts: WcOpts,
    files_from: Option<Vec<u8>>,
    total: TotalMode,
    debug: bool,
    operands: Vec<Vec<u8>>,
}

const TOTAL_ARGS: &[(&str, TotalMode)] = &[
    ("auto", TotalMode::Auto),
    ("always", TotalMode::Always),
    ("only", TotalMode::Only),
    ("never", TotalMode::Never),
];

/// argmatch for --total: exact or unique-prefix; GNU lists valid args.
fn argmatch_total(arg: &[u8]) -> Result<TotalMode, Vec<u8>> {
    for (name, m) in TOTAL_ARGS {
        if arg == name.as_bytes() {
            return Ok(*m);
        }
    }
    let matches: Vec<&(&str, TotalMode)> = TOTAL_ARGS
        .iter()
        .filter(|(name, _)| name.as_bytes().starts_with(arg))
        .collect();
    if matches.len() == 1 {
        return Ok(matches[0].1);
    }
    let mut m = Vec::new();
    m.extend_from_slice(if matches.is_empty() {
        b"invalid argument "
    } else {
        b"ambiguous argument "
    });
    m.extend_from_slice(&quote_locale(arg));
    m.extend_from_slice(b" for ");
    m.extend_from_slice(&quote_locale(b"--total"));
    m.extend_from_slice(b"\nValid arguments are:\n");
    for (i, (name, _)) in TOTAL_ARGS.iter().enumerate() {
        m.extend_from_slice(b"  - ");
        m.extend_from_slice(&quote_locale(name.as_bytes()));
        if i + 1 < TOTAL_ARGS.len() {
            m.push(b'\n');
        }
    }
    Err(m)
}

/// quote() for argmatch diagnostics (locale_quoting_style).
fn quote_locale(arg: &[u8]) -> Vec<u8> {
    sigmaos_wc::quote_locale(arg)
}

const LONGS: &[(&str, Option<char>, bool)] = &[
    // (name, short-equiv, takes_arg)
    ("bytes", Some('c'), false),
    ("chars", Some('m'), false),
    ("lines", Some('l'), false),
    ("words", Some('w'), false),
    ("debug", None, false),
    ("files0-from", None, true),
    ("max-line-length", Some('L'), false),
    ("total", None, true),
    ("help", None, false),
    ("version", None, false),
];

/// Permuting getopt_long "clLmw" emulation.
fn parse(args: &[OsString]) -> Parsed {
    let mut p = Parsed {
        opts: WcOpts::default(),
        files_from: None,
        total: TotalMode::Auto,
        debug: false,
        operands: Vec::new(),
    };
    let mut i = 0usize;
    let n = args.len();
    while i < n {
        let a = args[i].as_bytes();
        if a.len() >= 2 && a[0] == b'-' {
            if a == b"--" {
                p.operands
                    .extend(args[i + 1..].iter().map(|x| x.as_bytes().to_vec()));
                break;
            }
            if a.len() > 2 && a[1] == b'-' {
                // long option with unique-prefix matching
                let body = &a[2..];
                let (name, attached) = match body.iter().position(|&c| c == b'=') {
                    Some(p) => (&body[..p], Some(body[p + 1..].to_vec())),
                    None => (body, None),
                };
                let matches: Vec<&'static str> = LONGS
                    .iter()
                    .map(|(l, _, _)| *l)
                    .filter(|l| l.as_bytes().starts_with(name))
                    .collect();
                if matches.is_empty() {
                    let mut m = b"unrecognized option '--".to_vec();
                    m.extend_from_slice(body);
                    m.push(b'\'');
                    opt_fail(&m);
                }
                if matches.len() > 1 {
                    let mut m = b"option '--".to_vec();
                    m.extend_from_slice(body);
                    m.extend_from_slice(b"' is ambiguous");
                    for mm in &matches {
                        m.extend_from_slice(b"; possibilities: '--");
                        m.extend_from_slice(mm.as_bytes());
                        m.push(b'\'');
                    }
                    opt_fail(&m);
                }
                let lname = matches[0];
                let spec = LONGS.iter().find(|(l, _, _)| *l == lname).unwrap();
                match lname {
                    "help" => {
                        if attached.is_some() {
                            opt_fail(b"option '--help' doesn't allow an argument");
                        }
                        print!("{}", help_text());
                        exit(0);
                    }
                    "version" => {
                        if attached.is_some() {
                            opt_fail(b"option '--version' doesn't allow an argument");
                        }
                        print!("{}", VERSION);
                        exit(0);
                    }
                    "files0-from" | "total" => {
                        let val = match attached {
                            Some(v) => v,
                            None => {
                                // required_argument: consume next argv
                                i += 1;
                                if i >= n {
                                    let mut m = b"option '--".to_vec();
                                    m.extend_from_slice(lname.as_bytes());
                                    m.extend_from_slice(b"' requires an argument");
                                    opt_fail(&m);
                                }
                                args[i].as_bytes().to_vec()
                            }
                        };
                        if lname == "files0-from" {
                            p.files_from = Some(val);
                        } else {
                            match argmatch_total(&val) {
                                Ok(m) => p.total = m,
                                Err(m) => opt_fail(&m),
                            }
                        }
                    }
                    "debug" => {
                        if attached.is_some() {
                            opt_fail(b"option '--debug' doesn't allow an argument");
                        }
                        p.debug = true;
                    }
                    _ => {
                        // no-arg option possibly with short equiv
                        if attached.is_some() {
                            let mut m = b"option '--".to_vec();
                            m.extend_from_slice(lname.as_bytes());
                            m.extend_from_slice(b"' doesn't allow an argument");
                            opt_fail(&m);
                        }
                        apply_short(&mut p.opts, spec.1.unwrap() as u8);
                    }
                }
            } else {
                // short option cluster "clLmw"
                let mut j = 1usize;
                while j < a.len() {
                    let c = a[j];
                    match c {
                        b'c' | b'm' | b'l' | b'w' | b'L' => {
                            apply_short(&mut p.opts, c);
                        }
                        _ => {
                            let m = format!("invalid option -- '{}'", c as char).into_bytes();
                            opt_fail(&m);
                        }
                    }
                    j += 1;
                }
            }
            i += 1;
        } else {
            p.operands.push(a.to_vec());
            i += 1;
        }
    }
    if !(p.opts.lines || p.opts.words || p.opts.chars || p.opts.bytes || p.opts.max_line) {
        p.opts.lines = true;
        p.opts.words = true;
        p.opts.bytes = true;
    }
    p
}

fn apply_short(o: &mut WcOpts, c: u8) {
    match c {
        b'c' => o.bytes = true,
        b'm' => o.chars = true,
        b'l' => o.lines = true,
        b'w' => o.words = true,
        b'L' => o.max_line = true,
        _ => unreachable!(),
    }
}

// ---------------------------------------------------------------------------
// fstatus / number_width (wc.c)
// ---------------------------------------------------------------------------

struct FStatus {
    failed: bool,
    size: u64,
    is_reg: bool,
}

fn stat_path(path: &[u8]) -> FStatus {
    // "-" or empty means stdin -> fstat(0); we approximate with metadata
    // of /dev/stdin is wrong; use fstat via File::open("/dev/stdin")? For
    // width purposes stdin is non-regular -> minimum_width 7 anyway.
    let p = Path::new(std::ffi::OsStr::from_bytes(path));
    match fs::metadata(p) {
        Ok(md) => FStatus {
            failed: false,
            size: md.len(),
            is_reg: md.is_file(),
        },
        Err(_) => FStatus {
            failed: true,
            size: 0,
            is_reg: false,
        },
    }
}

fn stdin_fstatus() -> FStatus {
    // fstat(0): pipes/sockets/ttys are non-regular -> min width 7;
    // redirected regular files get real size.
    match fs::metadata("/proc/self/fd/0") {
        Ok(md) => FStatus {
            failed: false,
            size: md.len(),
            is_reg: md.is_file(),
        },
        Err(_) => FStatus {
            failed: true,
            size: 0,
            is_reg: false,
        },
    }
}

fn fstatus_for(name: Option<&[u8]>) -> FStatus {
    match name {
        None => stdin_fstatus(),
        Some(b"-") => stdin_fstatus(),
        Some(p) => stat_path(p),
    }
}

/// compute_number_width(): width 1 for the degenerate cases; else digits
/// of summed regular-file sizes, floored at 7 when any input is
/// non-regular. GNU's gate is `fstatus[0].failed <= 0` where failed is the
/// raw stat(2) result (0 or -1), so it passes even when the first file's
/// stat failed; only the synthetic failed=1 cases (nfiles==0 and the
/// single-file/single-count optimization) force width 1, and those are
/// handled by the caller before this runs.
fn compute_number_width(fstatus: &[FStatus]) -> usize {
    if fstatus.is_empty() {
        return 1;
    }
    let mut minimum_width = 1usize;
    let mut regular_total: u128 = 0;
    for f in fstatus {
        if !f.failed {
            if f.is_reg {
                regular_total += f.size as u128;
            } else {
                minimum_width = 7;
            }
        }
    }
    let mut width = 1usize;
    let mut t = regular_total;
    while t >= 10 {
        width += 1;
        t /= 10;
    }
    width.max(minimum_width)
}

// ---------------------------------------------------------------------------
// write_counts
// ---------------------------------------------------------------------------

fn write_counts(
    c: &Counts,
    opts: &WcOpts,
    width: usize,
    file: Option<&[u8]>,
    out: &mut impl Write,
) {
    let mut first = true;
    let mut emit = |v: u64, out: &mut dyn Write| {
        if first {
            let _ = write!(out, "{:>width$}", v, width = width);
            first = false;
        } else {
            let _ = write!(out, " {:>width$}", v, width = width);
        }
    };
    if opts.lines {
        emit(c.lines, out);
    }
    if opts.words {
        emit(c.words, out);
    }
    if opts.chars {
        emit(c.chars, out);
    }
    if opts.bytes {
        emit(c.bytes, out);
    }
    if opts.max_line {
        emit(c.linelength, out);
    }
    if let Some(f) = file {
        // filename printed raw unless it contains '\n' -> quotef
        let _ = out.write_all(b" ");
        if f.contains(&b'\n') {
            let _ = out.write_all(&quotef(f));
        } else {
            let _ = out.write_all(f);
        }
    }
    let _ = out.write_all(b"\n");
}

// ---------------------------------------------------------------------------
// files0-from name stream
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------

fn wc_open_error(path: &[u8], e: &io::Error) {
    let mut m = quotef(path);
    m.extend_from_slice(b": ");
    let s = e.to_string();
    match s.rfind(" (os error") {
        Some(i) => m.extend_from_slice(s.as_bytes()[..i].to_vec().as_slice()),
        None => m.extend_from_slice(s.as_bytes()),
    }
    diag(&m);
}

/// avx2_supported(): --debug prints whether the wc_lines fast path would
/// use AVX2, once per process (wc.c caches the function pointer).
fn avx2_debug_notice(debug: bool, opts: &WcOpts, utf8: bool) {
    if !debug {
        return;
    }
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    // Fast path (wc_lines) is used iff no chars-in-mb-locale, no words or
    // linelength, and not the bytes-only lseek path.
    let count_bytes = if utf8 {
        opts.bytes
    } else {
        opts.bytes || opts.chars
    };
    let count_chars = utf8 && opts.chars;
    let complicated = opts.words || opts.max_line;
    let bytes_only = count_bytes && !count_chars && !opts.lines && !complicated;
    if count_chars || complicated || bytes_only {
        return;
    }
    let supported = std::fs::read_to_string("/proc/cpuinfo")
        .map(|s| {
            s.lines()
                .any(|l| l.starts_with("flags") && l.split_whitespace().any(|f| f == "avx2"))
        })
        .unwrap_or(false);
    let msg: &[u8] = if supported {
        b"wc: using avx2 hardware support\n"
    } else {
        b"wc: avx2 support not detected\n"
    };
    let _ = io::stderr().write_all(msg);
}

/// wc_file(): open + count one input. Returns None when the open itself
/// fails (no counts line, per wc.c); otherwise (counts, ok) where ok is
/// false on a mid-stream read error — counts accumulated so far are still
/// reported, matching wc() calling write_counts() unconditionally.
fn wc_file(
    name: Option<&[u8]>,
    opts: &WcOpts,
    posixly_correct: bool,
    utf8: bool,
    debug: bool,
) -> Option<(Counts, bool)> {
    avx2_debug_notice(debug, opts, utf8);
    let disp: &[u8] = name.unwrap_or(b"standard input");
    let mut reader: Box<dyn Read> = match name {
        None | Some(b"-") => Box::new(io::stdin().lock()),
        Some(p) => match File::open(Path::new(std::ffi::OsStr::from_bytes(p))) {
            Ok(f) => Box::new(f),
            Err(e) => {
                wc_open_error(p, &e);
                return None;
            }
        },
    };
    let (c, err) = count_reader_partial(&mut reader, opts, posixly_correct, utf8);
    match err {
        Some(e) => {
            wc_open_error(disp, &e);
            Some((c, false))
        }
        None => Some((c, true)),
    }
}

fn main() {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let p = parse(&args);

    let posixly_correct = env::var_os("POSIXLY_CORRECT").is_some();
    let utf8 = is_utf8_locale();
    let opts = p.opts;

    // ---- collect file names ----
    // names: Vec<Option<Vec<u8>>> where None = stdin default.
    let mut names: Vec<Option<Vec<u8>>> = Vec::new();
    let mut ok = true;
    let mut files_from_stdin = false;

    if let Some(ff) = &p.files_from {
        if !p.operands.is_empty() {
            // "extra operand %s" + "file operands cannot be combined..."
            let mut m = b"extra operand ".to_vec();
            m.extend_from_slice(&quoteaf(&p.operands[0]));
            diag(&m);
            let _ = io::stderr()
                .lock()
                .write_all(b"file operands cannot be combined with --files0-from\n");
            let mut e = io::stderr().lock();
            let _ = e.write_all(&try_help());
            exit(1);
        }
        // open the name list
        let data: Vec<u8> = if ff == b"-" {
            files_from_stdin = true;
            let mut buf = Vec::new();
            if let Err(e) = io::stdin().lock().read_to_end(&mut buf) {
                let mut m = b"cannot read file names from ".to_vec();
                m.extend_from_slice(&quoteaf(ff));
                diag(&m);
                let _ = e;
                exit(1);
            }
            buf
        } else {
            match fs::read(Path::new(std::ffi::OsStr::from_bytes(ff))) {
                Ok(d) => d,
                Err(e) => {
                    let mut m = b"cannot open ".to_vec();
                    m.extend_from_slice(&quoteaf(ff));
                    m.extend_from_slice(b" for reading: ");
                    let s = e.to_string();
                    match s.rfind(" (os error") {
                        Some(i) => m.extend_from_slice(&s.as_bytes()[..i]),
                        None => m.extend_from_slice(s.as_bytes()),
                    }
                    diag(&m);
                    exit(1);
                }
            }
        };
        // NUL-separated tokens; a non-empty tail after the last NUL is
        // still a name (readtokens0 semantics).
        let toks: Vec<&[u8]> = data.split(|&b| b == 0).collect();
        let end = if toks.last().is_some_and(|t| t.is_empty()) {
            toks.len() - 1
        } else {
            toks.len()
        };
        for tok in &toks[..end] {
            names.push(Some(tok.to_vec()));
        }
    } else if p.operands.is_empty() {
        names.push(None); // stdin
    } else {
        for o in &p.operands {
            names.push(Some(o.clone()));
        }
    }

    // ---- fstatus for number_width ----
    // GNU stats all names upfront when nfiles is known (argv case and
    // regular-file --files0-from); streaming/unknown -> width 1.
    let width_known = if p.files_from.is_some() {
        // files0-from: nfiles known only if the source was a regular
        // file we could size; "-"/non-regular -> streaming -> width 1.
        match &p.files_from {
            Some(ff) if ff != b"-" => fs::metadata(Path::new(std::ffi::OsStr::from_bytes(ff)))
                .map(|m| m.is_file() && m.len() <= 10 * 1024 * 1024)
                .unwrap_or(false),
            _ => false,
        }
    } else {
        true
    };

    // Degenerate case: nfiles==1 && exactly one count -> fstatus.failed
    let single_count = [
        opts.lines,
        opts.words,
        opts.chars,
        opts.bytes,
        opts.max_line,
    ]
    .iter()
    .filter(|&&b| b)
    .count()
        == 1;

    let mut fstatus: Vec<FStatus> = Vec::new();
    let width = if p.total == TotalMode::Only || !width_known || (names.len() == 1 && single_count)
    {
        1
    } else {
        for nm in &names {
            fstatus.push(fstatus_for(nm.as_deref()));
        }
        compute_number_width(&fstatus)
    };

    // ---- process each name ----
    let mut total = Counts::default();
    let mut max_line_length = 0u64;
    let mut n_args = 0usize; // names yielded (for total auto)
    let mut stdout = io::stdout().lock();

    for (idx, nm) in names.iter().enumerate() {
        n_args += 1;
        let name: Option<&[u8]> = nm.as_deref();

        // zero-length file name diagnostics
        if let Some(n) = name {
            if n.is_empty() {
                match &p.files_from {
                    None => diag(b"invalid zero-length file name"),
                    Some(ff) => {
                        // "files_from:record-number: invalid zero-length..."
                        let mut m = quotef(ff);
                        m.extend_from_slice(b":");
                        m.extend_from_slice((idx + 1).to_string().as_bytes());
                        m.extend_from_slice(b": invalid zero-length file name");
                        diag(&m);
                    }
                }
                ok = false;
                continue;
            }
            if files_from_stdin && n == b"-" {
                let mut m = b"when reading file names from stdin, no file name of ".to_vec();
                m.extend_from_slice(&quoteaf(n));
                m.extend_from_slice(b" allowed");
                diag(&m);
                ok = false;
                continue;
            }
        }

        match wc_file(name, &opts, posixly_correct, utf8, p.debug) {
            Some((c, file_ok)) => {
                total.lines += c.lines;
                total.words += c.words;
                total.chars += c.chars;
                total.bytes += c.bytes;
                if c.linelength > max_line_length {
                    max_line_length = c.linelength;
                }
                if p.total != TotalMode::Only {
                    write_counts(&c, &opts, width, name, &mut stdout);
                }
                ok &= file_ok;
            }
            None => ok = false,
        }
    }

    // no names at all: argv case with zero operands can't happen (we
    // push None); files0-from with empty input yields nothing.
    if p.files_from.is_some() && names.is_empty() {
        // GNU: reads nothing, no implicit stdin.
    }

    // ---- total line ----
    if p.total != TotalMode::Never && (p.total != TotalMode::Auto || n_args > 1) {
        let tname: Option<&[u8]> = if p.total == TotalMode::Only {
            None
        } else {
            Some(b"total")
        };
        total.linelength = max_line_length;
        write_counts(&total, &opts, width, tname, &mut stdout);
    }

    let _ = stdout.flush();
    exit(if ok { 0 } else { 1 });
}
