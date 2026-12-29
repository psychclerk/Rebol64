# Rebol64 — REBOL v2 compatible interpreter in Rust

A from-scratch, console-first reimplementation of the REBOL v2 language
(Core 2.7.x semantics), targeting 100% compatibility with the original
interpreter's datatypes, natives, mezzanine, evaluator semantics, and the
`parse` dialect. View/VID GUI support is planned as a later milestone via an
immediate-mode Rust GUI backend.

## Usage

```
rebol                 # interactive console (REPL)
rebol script.r        # run a script
rebol -c "print 1+2"  # evaluate a one-liner (like rebol --do)
rebol -q              # quiet (no banner)
```

### GUI (REBOL/View `view`/`layout`)

Build with the `gui` feature and run on a desktop with a display:

```
cargo build --release --features gui     # Windows/macOS: window opens directly
./target/release/rebol examples/help.r  # the classic VID help demo
# Linux headless: xvfb-run -a ./target/release/rebol examples/help.r
```

Without `--features gui` (or without a display on Linux), `view` reports a
clean error and all console words still work.

## Architecture

```
source text -> reader (lexer+parser) -> Block tree -> evaluator -> Value
```

- `reader` — tokenizes and parses source into nested blocks (code is data)
- `value` — the full REBOL v2 datatype enum
- `format` — `mold`/`form` output rules per datatype
- `context` — objects and word binding
- `eval` — the evaluator: infix precedence, refinements, paths, do/reduce
- `natives` — the REBOL v2 native functions
- `mezz` — the mezzanine, written in REBOL itself and loaded at boot
- `parse` — the `parse` dialect engine
- `error` — the `error!` system

## Status

Milestone 1 (reader + mold/form) in progress. See the plan in PRs/issues.
