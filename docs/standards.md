# Code Standards

Usage only, rationale in ADR-0010.

## Run it

```text
mise run check           the whole gate; CI runs exactly this and nothing else
mise run lint            format + lints + comment check — what pre-commit runs
mise run test            cargo test --locked --workspace
mise run clippy          cargo clippy --locked --workspace --all-targets -- -D warnings
mise run comments        the ADR-0010 check on its own
mise run build           cargo build --locked --workspace — the binary, not a gate step, not in `check`
mise run install-hooks   once per clone: pre-commit runs lint, pre-push runs check
```

Every step is a task in this repo's `mise.toml`. A step that needs the client joins `lint` on the
ticket that creates the client, so the gate is never green by omission.

## Where it goes

```text
Cargo.toml                        the application, and the lint table every crate shares
src/<glossary noun>/                the domain slices, nouns from GLOSSARY.md
src/main.rs                       the CLI entry point: thin, and the only place anyhow is allowed
src/output.rs                     process streams, once something has to write to one
tests/                            integration tests, named after glossary behaviour
proto/                            the schema both sides generate from
frontend/                         the client: src/ hand-written, src/gen/ generated and gitignored
tools/                            gate tooling: judged by the same table, judging the application
```

`cargo run` at the root runs `review` — cargo selects the root package, so nothing in the manifest has
to say so. The gate's own commands say `--workspace`, because that same selection leaves `tools/`
unjudged (ADR-0011). A command for a named crate says so with `-p`, as `mise run comments` does. This is
a map of destinations, not an inventory: of the paths above, `src/<glossary noun>/`, `src/lib.rs` and
`src/main.rs` exist today — `src/output.rs` arrives with the first thing that writes to a stream, `tests/`
with the first test, `proto/` with the first message and `frontend/` with the client.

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

Three doc-*demanding* lints sit allowed in that same table — `missing_docs_in_private_items`,
`missing_errors_doc`, `missing_panics_doc` — because what each of them asks for is a `///` section, which
is the artefact ADR-0010 bans. The demands clippy makes instead are satisfiable in code: `#[must_use]`
where a value must be used, `#[must_use = "…"]` where a bare one would be refused as redundant.

`clippy` and `test` name `--workspace` rather than trusting cargo's crate selection.

`rustfmt.toml` pins `edition = "2024"`, `style_edition = "2024"` and `max_width = 100`. No crate may
relax the lint levels, and there is no way to suppress the comment checks.

## Changing a standard

Amend this file and the tooling that carries it in the same PR, and write the reason into `docs/adr/`.
