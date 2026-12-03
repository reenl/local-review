# Code Standards

Usage only, rationale in ADR-0010.

## Run it

```text
mise run check           the whole gate; CI runs exactly this and nothing else
mise run lint            format + lints + comment check + the client's lint, typecheck and format — what pre-commit runs
mise run test            the client's tests, then cargo test --locked --workspace
mise run clippy          cargo clippy --locked --workspace --all-targets -- -D warnings
mise run comments        the ADR-0010 check on .rs by rustc's lexer — tracked files, and untracked ones
                         git is not ignoring
mise run build           the client, then cargo build --locked --workspace — the binary, not a gate step, not in `check`
mise run "client:test"   vitest against the client's own components
mise run "client:gen"    protoc + ts-proto into frontend/src/gen, which is gitignored
mise run "client:build"  vite build into frontend/dist, the assets the binary serves
mise run dev             vite build --watch beside cargo run: the debug binary reads frontend/dist from disk
mise run install-hooks   once per clone: pre-commit runs lint, pre-push runs check
```

Every step is a task in this repo's `mise.toml`, which also pins `node` and `protobuf` so a clean clone
has the toolchain the gate assumes. A step that needs the client joins `lint` on the ticket that creates
the client, so the gate is never green by omission.

## Where it goes

```text
Cargo.toml                        the application, and the lint table every crate shares
src/main.rs                       the entry point: thin, and the only place anyhow is allowed
src/<noun>/                       a domain slice — #11 names four: diff, review_session, protocol, cli
src/<noun>/git.rs                 libgit2 plumbing, private to the slice that owns the diff
src/output.rs                     process streams, once something has to write to one
tests/                            integration tests, named after glossary behaviour
proto/                            the schema both sides generate from
src/protocol/generated.rs         the include site for generated Rust: judged, and the repo's only allow
frontend/                         the client: src/ hand-written, src/gen/ generated and gitignored
tools/                            gate tooling: judged by the same table, judging the application
```

`cargo run` at the root runs `review` — cargo selects the root package, so nothing in the manifest has
to say so. The gate's own commands say `--workspace`, because that same selection leaves `tools/`
unjudged (ADR-0011). A command for a named crate says so with `-p`, as `mise run comments` does. This is
a map of destinations, not an inventory: the tree today holds the four slices, `src/lib.rs`, `src/main.rs`,
`src/output.rs`, `proto/review.v1.proto`, `frontend/` and the tests named after glossary behaviour.

## Write like this

- **No source comments** (ADR-0010). No `//`, `///`, `//!` or `/* … */` in tracked `.rs`, `.ts`, `.mjs`
  or the script block of a `.vue`. The ban is what a parser reports as a comment, so template markup is
  outside it. What a thing does is its signature, how is the code, why is an ADR — so a justification
  belongs in a name, a type, a test or `docs/adr/`.
- **Rust is the application, Vue + TypeScript is the client.** No domain logic in any other language.
  Shell is dev-environment plumbing: hooks, task bodies, CI steps.
- **Nothing generated is committed.** Rust codegen lands in `OUT_DIR`, client codegen in gitignored
  `frontend/src/gen/`, and the schema they both read stays in `proto/`.
- **Vertical domain slices**: `src/<glossary noun>/`, nouns from `GLOSSARY.md`. A glossary noun owns
  behaviour; a module named after a transport (`git.rs`, `http.rs`, `output.rs`) is plumbing. `git.rs`
  stays private to the slice that owns the diff.
- **Nothing is public that the product is not.** Slices are `mod` in `src/lib.rs`, not `pub mod`; the
  crate's public surface is the entry point that produces the document and the exit code, and `tests/`
  drive the product through it. Measured, and the reason: clippy's doc-demanding lints reach
  crate-reachable items only, and what they demand is the comment ADR-0010 bans (ADR-0011).
- **No abstraction until there is a second call site.**
- **Output goes through `OutputWriter`** in `src/output.rs` — real implementation plus a test double, so
  no test captures stdout. Stderr has the same shape.
- **Errors**: `thiserror` domain errors per slice, `anyhow` only in `main.rs`.
- **Tests**: integration tests in `tests/`, named after glossary behaviour —
  `review_comment_anchor_never_moves.rs`, not `test_anchor.rs`. A test that can fail returns
  `Result<(), Box<dyn std::error::Error>>` and uses `?`; one that cannot fail returns nothing, because
  `unnecessary_wraps` refuses the wrapper. No `unwrap`, no `expect`, anywhere.

## What the gate rejects

A comment in a tracked source file: `.rs` through rustc's lexer in `comment-check`, `.ts`, `.mjs` and the
script block of a `.vue` through the client's ESLint rule. Unformatted code. Any clippy warning —
including the denies in the root `Cargo.toml`: `all` and `pedantic` as groups, then `unwrap_used`,
`expect_used`, `indexing_slicing`, `todo`, `dbg_macro`, `print_stdout`, `print_stderr`. A failing test.


`clippy` and `test` name `--workspace` rather than trusting cargo's crate selection.

`rustfmt.toml` pins `edition = "2024"`, `style_edition = "2024"` and `max_width = 100`. No crate may
relax the lint levels, and there is no way to suppress the comment checks. The shared table itself allows
`missing_docs_in_private_items` (ADR-0010); below it the only relaxation is `src/protocol/generated.rs`,
which allows the two lints `prost-build`'s own output trips (ADR-0013); the list is measured against
clippy, and an allow anywhere else reopens that ADR.

## Changing a standard

Amend this file and the tooling that carries it in the same PR, and write the reason into `docs/adr/`.
