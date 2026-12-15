# SigmaOS-wc

`SigmaOS-wc` is a byte-faithful Rust port of the `wc(1)` text component:
it prints newline, word, and byte counts for each file, matching the
reference implementation's counting rules, output format, and diagnostics.

## What it does

`wc [OPTION]... [FILE]...` writes line, word, character, byte, and
maximum-line-length counts to standard output.

Supported surface:

- **Counts** — `-c/--bytes`, `-m/--chars`, `-l/--lines`, `-w/--words`,
  `-L/--max-line-length`, in the reference order with width alignment.
- **Multibyte path** — full `mbrtowc`-equivalent UTF-8 decoding,
  including RFC-2279 5/6-byte forms, overlong/surrogate rejection,
  `iswprint`/`iswspace`/`iswnbspace`/`wcwidth` tables dumped from
  glibc locale data.
- **`--files0-from=F`** — NUL-separated file-name lists (including
  `-` for stdin), `readtokens0` semantics where a non-empty tail after
  the last NUL is still a name; zero-length names produce
  record-numbered diagnostics.
- **`--total=WHEN`** — `never`/`auto`/`always` total-line control.
- **`-` operand** — reads standard input; no operands also reads stdin.
- **Environment** — `POSIXLY_CORRECT` disables NBSP word separation;
  locale detection via `nl_langinfo(CODESET)`.

## Fidelity

Differential contract: output and diagnostics are byte-identical to
GNU `wc` 9.4 for the supported option surface. Verified against the
system `wc` across the full option matrix plus 1500 randomized binary
inputs (0 diffs).

## Development

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

`src/lib.rs` contains the counting engine (`count_reader`,
`count_mb`/`count_simple`, UTF-8 decoder, quotearg diagnostics);
`src/main.rs` is the CLI (getopt_long emulation, `--files0-from`
handling, width computation, total-line logic).
