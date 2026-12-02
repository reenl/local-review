# Code Standards

**The linters are the standard.** They are files in this repo, not conventions to remember: `mise.toml`
(task graph), `Cargo.toml` (`[workspace.lints.clippy]`), `rustfmt.toml`, `tools/comment-check/`,
`.githooks/`, `.github/workflows/check.yml`. This document points at them and records *why* each is set
the way it is. If a rule here is not enforced by a program in the gate, it is not a standard and does
not belong in this file.

ADR-0010 (no source comments) is the decision behind the comment checks. `GLOSSARY.md` is the
vocabulary; the glossary's nouns name the modules.

## Languages

- **Rust** is the application. **Vue + TypeScript** is the client. Nothing else is in the app.
- **No domain logic in any other language.** If a calculation about **Base**, **Head**, a **Diff
  version**, an **Anchor** or a line number happens somewhere other than the Rust slices, it is in the
  wrong place.
- **Shell is dev-environment plumbing only**: the git hooks, task bodies, CI steps. It is not where the
  product's behaviour lives, and a shell file that computes something about a diff is a design error.

## No source comments (ADR-0010)

No `//`, `///`, `//!`, `/* … */` in tracked `.rs`, `.ts` and `.vue` files; no `<!-- -->` in tracked
`.vue` and `.html` files.

- **What a thing does**: its signature. **How**: the code. **Why**: an ADR in `docs/adr/`.
- **Scope is `git ls-files`.** There is no path allowlist, no suppression directive and no override —
  and none is needed: `target/`, `node_modules/`, `frontend/dist/`, `frontend/src/gen/` and every
  vendored dependency are untracked, so they are not this repo's code. A file cannot become exempt; it
  can only stop being part of the repo, which is a different decision on a different ticket.
- **Not covered**: `.proto`, TOML, JSON, YAML and Markdown. A `#` in `Cargo.toml` is config narration
  and a `.proto` comment keeps field numbers legible for wire compatibility; neither is source
  narration. This boundary is deliberate, not an oversight.
- **Nothing generated is committed.** `prost-build` writes Rust into `OUT_DIR` and the crate pulls it in
  with `include!(concat!(env!("OUT_DIR"), …))`; the client's generated protobuf TypeScript is written to
  gitignored `frontend/src/gen/`. Generated code is comment-heavy by construction, so the rule never has
  to reach around a generator: there is no generated file in the repo. ESLint and prettier traverse the
  disk rather than git, so *they* need the paths ignored explicitly — `.gitignore` plus
  `frontend/.prettierignore` and the ESLint config's `ignores`.
- **The enforcers**: `tools/comment-check` for Rust, a local ESLint rule for TypeScript and Vue, and one
  gate step for `<!--`.

## Layout

```text
/
├── Cargo.toml                    workspace + [workspace.lints.clippy]
├── Cargo.lock                    committed; --locked everywhere
├── rustfmt.toml
├── mise.toml                     the task graph
├── proto/                        the single schema source, read by Rust and the client
├── crates/review/                the application crate
│   └── src/
│       ├── main.rs               anyhow is confined here
│       ├── output.rs             transport plumbing: the only place a process stream is touched
│       └── <glossary noun>/
│           ├── mod.rs            the slice's own types
│           ├── git.rs            private to the slice that owns the diff
│           ├── http.rs
│           └── util.rs
├── frontend/                     Vue client: prettier config, ESLint config, gitignored src/gen/
├── tools/comment-check/          gate tool, workspace member
├── tests/                        integration tests, named after glossary behaviour
├── .githooks/                    pre-commit, pre-push
└── .github/workflows/check.yml
```

- **Vertical domain slices**: `src/<glossary noun>/`. A module named after a glossary noun owns
  behaviour; a module named after a transport (`git.rs`, `http.rs`, `output.rs`) is pure plumbing.
- `git.rs` is **private inside the slice that owns the diff**. Nothing reaches past it into libgit2.
- **No abstraction until there is a second call site.** One caller means one concrete type.
- **Errors**: `thiserror` domain errors per slice; `anyhow` appears only in `main.rs`.
- **Tests**: integration tests under `tests/`, named after glossary behaviour —
  `review_comment_anchor_never_moves.rs`, not `test_anchor.rs`. Unit tests live in the module they test.
  Test functions return `Result<(), Box<dyn std::error::Error>>` and use `?`; `unwrap` and `expect` are
  denied in tests too.
- **The output boundary**: `src/output.rs` defines `OutputWriter` (`write_line`/`write_str`) with one
  real implementation that holds the process stream and a test double that collects lines, so no test
  captures stdout. Slices take `&dyn OutputWriter`. Stderr gets the same shape. This is how the tool
  prints `Review open at http://127.0.0.1:<port>` and, later, the review markdown (ADR-0001) without
  scattering output calls through the domain.

## The gate: one definition of green

`mise.toml` is a file in this repo, not a global thing: it defines the tasks, and `mise run check` runs
**this repo's** `check` task.

```text
mise run check
  mise run lint
    cargo fmt --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo run --locked -p comment-check
  cargo test --locked
```

`check` is the only thing CI runs, so the rules exist in one place and a workflow cannot drift from
them. `.githooks/pre-commit` runs `lint` and `.githooks/pre-push` runs `check`; hooks are committed in
the repo and enabled per clone with `mise run install-hooks`. A hook is convenience — CI is the backstop,
and a hook that fails is not a reason to reach for `--no-verify`.

Steps that need a client join `lint` on the ticket that creates the client, never before. A step is
absent rather than present-and-skipped, so a green gate is never green by omission: when `frontend/`
exists, prettier's `--check` (at `printWidth = 100`, matching Rust's `max_width`), the ESLint run with
the comment rule, and an `rg` step for `<!--` in `.vue` and `.html` all become part of `lint`.

## `[workspace.lints.clippy]` — why it is written the way it is

Deny `all`, deny `pedantic`, then deny `unwrap_used`, `expect_used`, `indexing_slicing`, `todo`,
`dbg_macro`, `print_stdout` and `print_stderr` individually, and allow exactly one lint back. Every
member crate opts in with `[lints] workspace = true`.

- **`priority = -1` on the groups is not style.** A lint group and an individual lint at the same
  priority is a hard error (`lint group all has the same priority (0) as a lint`), so groups sit lower
  and the individual denies override them.
- **`missing_docs_in_private_items = "allow"` is required by ADR-0010, not an exception to it.** It is in
  `pedantic` and its fix is *to write a comment*. A deny-list that demands comments cannot coexist with
  a rule banning them. It is the only lint level in the file that is not a deny.
- **A member crate cannot soften the gate.** Cargo refuses `[lints] workspace = true` alongside a local
  `[lints.clippy]` table (`cannot override workspace.lints in lints`): inherit, or declare your own
  table from scratch. Inheriting is the rule.
- **`print_stdout` and `print_stderr` stay denied with no exceptions anywhere**, `tools/comment-check`
  included. They fire on the `println!`/`eprintln!` macros; the sanctioned way to reach a process stream
  is a handle in a named transport module — `src/output.rs` for the app, and the gate tools themselves
  (`writeln!(std::io::stdout(), …)`). Grep for `io::stdout` and `io::stderr` and you have the complete
  list of places this program speaks.
- **`arithmetic_side_effects` was tried and dropped.** Measured on this machine before the deny-list was
  committed: it produced 6 errors in the 60-line `comment-check` tool (`found += 1`,
  `offset += token.len`), and the diff walker is exactly that shape. Its warning is real but is not this
  product's risk — line counts are bounded by file size, and the failure that matters is off-by-*one*,
  which no lint detects. Line maths is guarded by integration tests named after glossary behaviour.
  Re-add it if a genuine overflow case appears.

## `rustfmt.toml`

A pin, not a style guide: `edition = "2024"`, `style_edition = "2024"`, `max_width = 100`. Stable
options only — rustfmt 1.10.0 with no rustup, so the nightly-only ones (`imports_granularity`,
`group_imports`, `wrap_comments`) are unavailable and must never appear in the file. Anything else added
here is an amendment to this document.

## `tools/comment-check`

`rustc_lexer` is rustc's own lexer, published on crates.io: it reports `LineComment` and
`BlockComment { terminated }` as tokens, so `"https://github.com/a/b//c"`, `r"//not a comment"` and
`'\\'` are strings rather than findings. Exact, not a pattern match with a documented blind spot —
`grep` was rejected because `//` appears inside string literals this tool will build constantly, and a
textual scan either false-positives on real code or grows exemptions, which is the thing being banned.

**dylint and `cargo-lints` were rejected for a machine reason**, recorded so the door stays open: both
compile against rustc's internal crates, and `rustc-dev` is in no enabled repo here, is not in AUR (404),
and this box has no rustup — `librustc_(middle|session|hir|ast)` are absent. If the toolchain story
changes, a clippy-side lint replaces this tool and nothing about the rule changes.

## The client's linters

ESLint ships **no built-in `no-comments` rule** (checked on 9.39.5 and 10.16.0: 294 rules, none named
that), so the ban in `.ts` and `.vue` is a local rule in the client's ESLint config, and prettier is the
rustfmt counterpart. Template comments need a separate step: `vue-eslint-parser` discards them entirely
— neither `ast.comments` nor a node, probed against `eslint-plugin-vue` 10.13.0 — and a Vite scaffold's
own `index.html` carries them, so a rule covering only `<script>` blocks would fail on day one. HTML
comment syntax has no string literal to be confused with, so `rg` is exact there.

## How work lands

One ticket, one branch named after the ticket, one pull request, `mise run check` green before merge.
A ticket that needs a standard changed amends this document and the tooling that carries it, in the same
PR.

## Machine facts these numbers were measured against

Arch Linux, no rustup. rustc and cargo 1.99.1, clippy 0.1.99, rustfmt 1.10.0 (edition 2024 available).
node 26.13.0, npm 11.20.0 via mise. mise 2026.11.0 (`mise-action` v5.5.0). eslint 10.16.0, 9.39.5
checked too; `eslint-plugin-vue` 10.13.0; prettier 3.10.1. `rustc_lexer` 0.1.0. No `rustc-dev` package in
any enabled repo and none in AUR, so no `rustc_private` crates are available.
