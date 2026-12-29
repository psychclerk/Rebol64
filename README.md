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

### GUI (REBOL/View `view`/`layout`) — Tauri WebView backend

The egui backend was replaced by [Tauri](https://tauri.app): `view` serializes the
VID face tree to JSON, an embedded WebView (`assets/index.html`) renders it as
absolutely-positioned HTML/CSS (colors, sizes, images, lists), and clicks/keys
are sent back as Tauri events that dispatch into the evaluator (action blocks
run with `value` bound; keys go to `insert-event-func` handlers).

```
cargo build --release --features gui
./target/release/rebol examples/help.r
```

System requirements for the `gui` feature: Windows (WebView2, built in),
macOS (WKWebView, built in), Linux (`apt install libwebkit2gtk-4.1-dev
pkg-config` etc.). Headless console build (default) needs nothing extra; `view`
there reports a clean error.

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
