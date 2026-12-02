# Code Standards

Usage only. The reasons — both halves, the comment ban and the gate — are ADR-0010.

## Run it

```text
mise run check           the whole gate; CI runs exactly this and nothing else
mise run lint            format + lints + comment check — what pre-commit runs
mise run test            cargo test --locked
mise run clippy          any single step on its own
mise run install-hooks   once per clone: pre-commit runs lint, pre-push runs check
```

Every step is a task in this repo's `mise.toml`. A step that needs the client joins `lint` on the
ticket that creates the client, so the gate is never green by omission.

## Write like this

- **No source comments** (ADR-0010). No `//`, `///`, `//!` or `/* … */` in tracked `.rs`, `.ts` or
  `.vue`; no `<!-- -->` in tracked `.vue` or `.html`. What a thing does is its signature, how is the
  code, why is an ADR — so a justification belongs in a name, a type, a test or `docs/adr/`.
- **Rust is the application, Vue + TypeScript is the client.** No domain logic in any other language.
  Shell is dev-environment plumbing: hooks, task bodies, CI steps.
- **Nothing generated is committed.** Rust codegen lands in `OUT_DIR`, client codegen in gitignored
  `frontend/src/gen/`, and the schema they both read stays in `proto/`.
- **Vertical domain slices**: `src/<glossary noun>/`, nouns from `GLOSSARY.md`. A glossary noun owns
  behaviour; a module named after a transport (`git.rs`, `http.rs`, `output.rs`) is plumbing. `git.rs`
  stays private to the slice that owns the diff.
- **No abstraction until there is a second call site.**
- **Output goes through `OutputWriter`** in `src/output.rs` — real implementation plus a test double, so
  no test captures stdout. Stderr has the same shape.
- **Errors**: `thiserror` domain errors per slice, `anyhow` only in `main.rs`.
- **Tests**: integration tests in `tests/`, named after glossary behaviour —
  `review_comment_anchor_never_moves.rs`, not `test_anchor.rs`. Test functions return
  `Result<(), Box<dyn std::error::Error>>`; no `unwrap`, no `expect`.

## What the gate rejects

A comment in a tracked source file. Unformatted code. Any clippy warning — including the denies in the
root `Cargo.toml`: `all` and `pedantic` as groups, then `unwrap_used`, `expect_used`,
`indexing_slicing`, `todo`, `dbg_macro`, `print_stdout`, `print_stderr`. A failing test.

`rustfmt.toml` pins `edition = "2024"`, `style_edition = "2024"` and `max_width = 100`. No crate may
relax the lint levels, and there is no way to suppress the comment checks.

## Changing a standard

Amend this file and the tooling that carries it in the same PR, and write the reason into `docs/adr/`.
