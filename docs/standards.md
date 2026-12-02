# Code Standards

**The linters are the standard.** Every rule below exists as a program that fails `mise run check`.
This document is an index to those programs, written so a contributor can see the whole gate at once;
it is not the enforcement, and nothing here asks a reviewer or an agent to remember a convention. If a
rule is not enforced by a tool in the gate, it is not a standard and does not belong in this file.

ADR-0010 (no source comments) is the decision behind the comment checks. `GLOSSARY.md` is the
vocabulary; the glossary's nouns name the modules.

## Languages

- **Rust** is the application. **Vue + TypeScript** is the client. Nothing else is in the app.
- **No domain logic in any other language.** If a calculation about **Base**, **Head**, a **Diff
  version**, an **Anchor** or a line number happens somewhere other than the Rust slices, it is in the
  wrong place.
- **Shell is dev-environment plumbing only**: task bodies, git hooks, CI steps. It is not a place the
  product's behaviour lives, and a `.sh` file that computes something about a diff is a design error.

## No source comments (ADR-0010)

No `//`, `///`, `//!`, `/* … */` in tracked `.rs`, `.ts` and `.vue` files; no `<!-- -->` in tracked
`.vue` and `.html` files.

- **What a thing does**: its signature. **How**: the code. **Why**: an ADR in `docs/adr/`.
- **Scope is `git ls-files`.** There is no path allowlist and no suppression directive, and none is
  needed: `target/`, `node_modules/`, `frontend/dist/`, `frontend/src/gen/` and every vendored
  dependency are untracked, so they are not this repo's code. Adding a path to an exemption list is
  not available; a file becomes exempt by ceasing to be tracked, which is a different decision.
- **Not covered**: `.proto`, TOML, JSON, YAML and Markdown. A `#` in `Cargo.toml` is config narration
  and a `.proto` comment keeps field numbers legible for wire compatibility; neither is source
  narration. This boundary is deliberate, not an oversight.
- **Nothing generated is committed.** `prost-build` writes Rust into `OUT_DIR` and the crate pulls it
  in with `include!(concat!(env!("OUT_DIR"), …))`; the client's generated protobuf TypeScript is
  written to gitignored `frontend/src/gen/`. Generated code is comment-heavy by construction, and this
  rule never has to reach around a generator because there is no generated file in the repo. Note that
  ESLint and prettier read the disk rather than git, so they get explicit `ignores` for those paths —
  see the frontend section.
- **The enforcers**: `tools/comment-check` (rustc's own lexer, `rustc_lexer`), a local ESLint rule,
  and one `rg` step for `<!--`.

## Layout

```
/
├── AGENTS.md
├── GLOSSARY.md
├── Cargo.toml                    workspace + [workspace.lints]
├── Cargo.lock                    committed; --locked everywhere
├── rustfmt.toml
├── mise.toml                     tools pinned, the task graph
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
├── frontend/                     Vue client; eslint.config.mjs, prettier config
│   └── src/gen/                  generated protobuf TS, gitignored
├── tools/comment-check/          gate tool, workspace member
├── tests/                        integration tests, named after glossary behaviour
├── .githooks/                    pre-commit, pre-push
└── .github/workflows/check.yml
```

- **Vertical domain slices**: `src/<glossary noun>/`. A module named after a glossary noun owns
  behaviour; a module named after a transport (`git.rs`, `http.rs`, `stdout`) is pure plumbing.
- `git.rs` is **private inside the slice that owns the diff**. Nothing reaches past it into libgit2.
- **No abstraction until there is a second call site.** One caller means one concrete type.
- **Errors**: `thiserror` domain errors per slice; `anyhow` appears only in `main.rs`.
- **Tests**: integration tests under `tests/`, named after glossary behaviour —
  `review_comment_anchor_never_moves.rs`, not `test_anchor.rs`. Unit tests live in the module they
  test. Test functions return `Result<(), Box<dyn std::error::Error>>` and use `?`; `unwrap` and
  `expect` are denied in tests too.
- **The output boundary**: `src/output.rs` defines `OutputWriter` (`write_line`/`write_str`) with a
  real implementation that holds the process stream and a test double that collects lines, so no test
  captures stdout. Slices take `&dyn OutputWriter`. Stderr gets the same shape. This is how the tool
  prints `Review open at http://127.0.0.1:<port>` and, later, the review markdown (ADR-0001) without
  scattering output calls through the domain.

## The gate: one definition of green

`mise.toml` is a file in this repo, not a global thing: it pins the tools the repo needs (node 26 for
the client) and defines the tasks. `mise run check` runs **this repo's** `check` task. CI runs the
same task, so there is exactly one definition of green and no second copy of the rules in a workflow.

`check` = `lint` + `test`. `lint` = format, lints, comments, and — once the client exists — its
formatter and linter. CI runs `check`; `pre-commit` runs `lint`, `pre-push` runs `check`.

### `mise.toml`

```toml
[tools]
node = "26"

[tasks.fmt-check]
run = "cargo fmt --check"

[tasks.clippy]
run = "cargo clippy --locked --all-targets -- -D warnings"

[tasks.comments]
run = "cargo run --locked -p comment-check"

[tasks.lint]
depends = ["fmt-check", "clippy", "comments"]

[tasks.test]
run = "cargo test --locked"

[tasks.check]
depends = ["lint", "test"]

[tasks.install-hooks]
run = "git config core.hooksPath .githooks"
```

Rust is deliberately **not** in `[tools]`: this box uses Arch's `rust` package and has no rustup, and a
mise-installed Rust would be a second, rustup-managed toolchain under the one the ADRs and the
lint-version facts below were measured against.

### `Cargo.toml` (root)

```toml
[workspace]
members = ["crates/review", "tools/comment-check"]
resolver = "2"

[workspace.lints.clippy]
all = { level = "deny", priority = -1 }
pedantic = { level = "deny", priority = -1 }
unwrap_used = "deny"
expect_used = "deny"
indexing_slicing = "deny"
todo = "deny"
dbg_macro = "deny"
print_stdout = "deny"
print_stderr = "deny"
missing_docs_in_private_items = "allow"
```

Every member crate opts in with `[lints] workspace = true`. Cargo refuses to mix that with a local
`[lints.clippy]` table (`cannot override workspace.lints in lints`), so a crate cannot soften the
gate for itself: it either inherits or declares its own table from scratch. Inheriting is the rule.

- **`priority = -1` on the groups is not style.** A lint group and an individual lint at the same
  priority is a hard error (`lint group all has the same priority (0) as a lint`); groups must sit at a
  lower priority so the individual denies can override them.
- **`missing_docs_in_private_items = "allow"` is required by ADR-0010, not an exception to it.** It is
  in `pedantic`, and its fix is *to write a comment*. A deny-list that demands comments cannot coexist
  with a rule banning them. This is the only lint level in the file that is not a deny.
- **`print_stdout` and `print_stderr` stay denied with no exceptions anywhere**, including in
  `tools/comment-check`. They fire on the `println!`/`eprintln!` macros; the sanctioned way to reach a
  process stream is a handle in a named transport module — `src/output.rs` for the app, and the gate
  tools themselves (`writeln!(std::io::stdout(), …)`). Grep for `io::stdout` and `io::stderr` and you
  have the complete list of places this program speaks.
- **`arithmetic_side_effects` was tried and dropped.** Measured on this machine: it produced 6 errors
  in the 60-line `comment-check` tool (`found += 1`, `offset += token.len`), and the diff walker is
  exactly that shape — line-number arithmetic. Its warning is real but not this product's risk: line
  counts are bounded by file size, and the failure that matters is off-by-*one*, which no lint detects.
  Line maths is guarded by integration tests named after glossary behaviour. Re-add it if a genuine
  overflow case ever appears.

### `rustfmt.toml`

A pin, not a style guide. Stable options only — this box has rustfmt 1.10.0 with no rustup, so
nightly-only options (`imports_granularity`, `group_imports`, `wrap_comments`) are unavailable and
must not appear in the file. Anything added here is an amendment to this document.

```toml
edition = "2024"
style_edition = "2024"
max_width = 100
```

### `tools/comment-check/`

`Cargo.toml`:

```toml
[package]
name = "comment-check"
version = "0.1.0"
edition = "2024"
description = "Gate tool: fails when a tracked .rs file contains a source comment (ADR-0010)"

[dependencies]
rustc_lexer = "0.1"

[lints]
workspace = true
```

`src/main.rs`:

```rust
use rustc_lexer::{TokenKind, tokenize};
use std::io::Write;
use std::process::Command;

fn report(path: &str, text: &str, offset: usize, kind: &str) {
    let prefix = &text[..offset];
    let line = prefix.matches('\n').count() + 1;
    let col = offset - prefix.rfind('\n').map_or(0, |i| i + 1) + 1;
    writeln!(std::io::stdout(), "{path}:{line}:{col}: {kind}").unwrap_or_default();
}

fn check(path: &str, text: &str) -> usize {
    let mut offset = 0;
    let mut found = 0;
    for token in tokenize(text) {
        match token.kind {
            TokenKind::LineComment => {
                report(path, text, offset, "line comment");
                found += 1;
            }
            TokenKind::BlockComment { terminated } => {
                let kind = if terminated {
                    "block comment"
                } else {
                    "unterminated block comment"
                };
                report(path, text, offset, kind);
                found += 1;
            }
            _ => {}
        }
        offset += token.len;
    }
    found
}

fn tracked_paths(suffix: &str) -> Vec<String> {
    let Ok(output) = Command::new("git").args(["ls-files", "-z"]).output() else {
        writeln!(std::io::stderr(), "comment-check: git ls-files failed").unwrap_or_default();
        std::process::exit(1);
    };
    String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter(|path| path.ends_with(suffix))
        .map(String::from)
        .collect()
}

fn main() {
    let mut found = 0;
    for path in tracked_paths(".rs") {
        let Ok(text) = std::fs::read_to_string(&path) else {
            writeln!(std::io::stderr(), "comment-check: cannot read {path}").unwrap_or_default();
            std::process::exit(1);
        };
        found += check(&path, &text);
    }
    if found > 0 {
        writeln!(
            std::io::stdout(),
            "{found} source comment(s): ADR-0010 bans them, docs/standards.md says what to do instead"
        )
        .unwrap_or_default();
        std::process::exit(1);
    }
}
```

`rustc_lexer` is rustc's own lexer, published on crates.io: it reports `LineComment` and
`BlockComment { terminated }` as tokens, so `"https://github.com/a/b//c"`, `r"//not a comment"` and
`'\\'` are strings, not findings. This is exact rather than a pattern match with a documented blind
spot. Verified on this machine against a workspace containing all three of those cases.

### `frontend/` — prettier and ESLint

Prettier is the rustfmt counterpart: `prettier --check`, `printWidth = 100` to match Rust's
`max_width`. It never strips comments, so it is formatting only.

ESLint has **no built-in `no-comments` rule** (checked on 9.39.5 and 10.16.0: no such rule exists), so
the ban is a local rule. `frontend/eslint-rules/no-comments.mjs`:

```js
export default {
  meta: { type: "problem", schema: [] },
  create(context) {
    return {
      Program() {
        for (const c of context.sourceCode.getAllComments()) {
          context.report({ loc: c.loc, message: "no comments (ADR-0010)" });
        }
      },
    };
  },
};
```

`frontend/eslint.config.mjs`:

```js
import vueParser from "vue-eslint-parser";
import tsParser from "@typescript-eslint/parser";
import noComments from "./eslint-rules/no-comments.mjs";

export default [
  {
    ignores: ["dist/**", "src/gen/**"],
    files: ["**/*.ts", "**/*.vue"],
    plugins: { local: { rules: { "no-comments": noComments } } },
    rules: { "local/no-comments": "error" },
    languageOptions: { parser: vueParser, parserOptions: { parser: tsParser } },
  },
];
```

The `ignores` entry is load-bearing. ESLint and prettier walk the **disk**, not git, so generated
TypeScript sitting in gitignored `frontend/src/gen/` would be linted by a rule that can never pass on
it. `frontend/.prettierignore` carries the same two paths. The `rg` step needs no such entry: ripgrep
already honours `.gitignore`.

`frontend/package.json` devDependencies (versions as measured on this box): `eslint`,
`vue-eslint-parser`, `@typescript-eslint/parser`, `typescript`, `eslint-plugin-vue`, `prettier`.

The gate steps enter `mise.toml` on the ticket that creates `frontend/`, never before:

```toml
[tasks.prettier-check]
dir = "frontend"
run = "npm exec prettier --check \"**/*.{ts,vue,html}\""

[tasks.eslint]
dir = "frontend"
run = "npm exec eslint ."

[tasks.html-comments]
run = "! rg -l '<!--' -g '*.vue' -g '*.html'"
```

and join `lint`'s `depends`. Until then they are absent rather than present-and-skipped, so a green
gate is never green by omission.

**`<!--` needs its own step**: `vue-eslint-parser` discards template comments entirely — they appear
neither in `ast.comments` nor as nodes — so ESLint structurally cannot see them (probed on
`eslint-plugin-vue` 10.13.0). A Vite scaffold's own `index.html` carries comments, so a rule that only
covers `<script>` blocks would fail on the first day the client exists. HTML comment syntax has no
string literal to be confused with, so `rg` is exact here.

### `.githooks/pre-commit` and `.githooks/pre-push`

```sh
#!/bin/sh
exec mise run lint
```

```sh
#!/bin/sh
exec mise run check
```

Hooks are committed in the repo and enabled once per clone with `mise run install-hooks`
(`git config core.hooksPath .githooks`), documented in `CONTRIBUTING.md`. `mise generate
git-pre-commit` can write the hook body; the committed files are the source of truth so a reviewer can
see what runs before a commit lands. A hook is a convenience — CI is the backstop, and a hook that
fails is not a reason to reach for `--no-verify`.

### `.github/workflows/check.yml`

```yaml
name: check

on:
  push:
  pull_request:

permissions:
  contents: read

jobs:
  check:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@v7
      - uses: jdx/mise-action@v5
      - run: mise run check
```

The workflow installs no toolchain of its own and runs no cargo command: `mise run check` is the
standard, and a workflow that repeated it would be a second copy of the rules. No musl release job —
packaging is out of this map's scope. `protoc` for the codegen step is a concern for the protobuf
ticket, not for this file.

## How work lands

One ticket, one branch named after the ticket, one pull request, `mise run check` green before merge.
Branches are not merged by the ticket that opened them.

## Machine facts these numbers were measured against

Arch Linux, no rustup. rustc and cargo 1.99.1, clippy 0.1.99, rustfmt 1.10.0 (edition 2024
available). node 26.13.0, npm 11.20.0 via mise. mise 2026.11.0 (`mise-action` v5.5.0). eslint 10.16.0
(9.39.5 checked too), `eslint-plugin-vue` 10.13.0, prettier 3.10.1. `rustc_lexer` 0.1.0. No
`rustc-dev` package in any enabled repo and none in AUR, so no `rustc_private` crates are available.
