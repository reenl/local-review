# The application is the repo root, and everything else in it is a module

The repo root is the `review` package: `src/` is the application, `tests/` its tests, and every domain
slice is a module inside that one crate. The workspace exists so that `tools/comment-check` can
inherit the same lint table and share one `Cargo.lock`. The gate tool is a side thing; it is not the
deliverable, and it does not shape where the application lives.

A crate boundary costs a manifest, a compile seam and a `[lints] workspace = true` stanza, and buys a hard
boundary plus independent versioning. Nothing in this product needs either — no slice is reused by another
program, and nothing here crosses a process boundary. The boundaries that do matter are module visibility:
`mod git` private inside the slice that owns the diff is unreachable from every other module, which is
what the standard's `git.rs` rule leans on. The rule that stops a module growing a trait before it has a
second call site is the same rule that stops a module becoming a crate.

## Considered options

- **`crates/review/`, with `crates/` as the home for application crates** — rejected: a `crates/`
  directory is a promise of siblings, and this decision says there is one. It also puts the thing you run
  under a folder named for a packaging choice, beside a folder named for a side tool. It buys nothing
  either: measured both ways, a bare `cargo run` needs `default-members` in that layout and needs nothing
  in this one, and in both layouts a bare `cargo test` or `cargo clippy --all-targets` judges the
  application alone, so the gate has to say `--workspace` regardless.
- **One crate per slice** (`review-diff`, `review-session`, …) — rejected: the boundary it would buy is
  one `mod` already draws. `git2` reachable only through the slice that owns the diff is held by privacy
  inside a crate, and a crate edge holds it no better, at the cost of a manifest per slice.
- **Keeping `tools/comment-check` out of the workspace entirely**, with its own manifest and lock file —
  rejected: it is a side thing, not an exemption. Out of the workspace it stops inheriting the deny-list
  and this repo grows a second `Cargo.lock` to judge one 60-line tool.
- **`default-members = ["."]`** — rejected: with a root package, cargo's own selection *is* the root
  package. A manifest key that looks load-bearing while doing nothing is a thing someone later changes
  by accident.

## Consequences

- A bare `cargo run` at the root runs `target/debug/review`, which is the destination's command, with no
  manifest help. A bare `cargo test` or `cargo clippy --all-targets` covers the root package only —
  measured: `Checking review` and no `comment-check` — so the gate names what it judges: `cargo clippy
  --locked --workspace --all-targets -- -D warnings` and `cargo test --locked --workspace`. Leaving the
  selection to cargo would be green for the application while the one crate here with real code in it goes
  unjudged, which ADR-0010 forbids. `cargo fmt` picks up every member by itself and needs no flag.
- The root package needs `[lints] workspace = true` like any other member. Measured: without it the
  deny-list reaches the application as warnings rather than denies — survivable only because the gate adds
  `-D warnings`, which is not something a gate should be load-bearing for.
- A slice is a directory under `src/` named after a glossary noun, with plumbing modules named after
  their transport (`git.rs`, `http.rs`, `output.rs`, and the `cli` that is all three). Which slices exist
  is the spec's decision, not this one's: #11 names `diff`, `review_session`, `protocol` and `cli`, and
  the scaffold exists so those four have somewhere to land. A second *crate* is a decision that reopens
  this ADR, not a `mkdir`; a second application is out of this map's scope.
- **The crate's public surface is the product's contract; everything else is private.** `src/lib.rs`
  declares the slices with `mod`, not `pub mod`, and what `tests/` drives is the entry point — the thing
  that produces a document and an exit code, which is what ADR-0001 and ADR-0009 say the product *is*.
  A slice's own plumbing is private one level further down: `mod git` inside the slice, never
  `pub mod git`.
- That privacy also settles a collision ADR-0010 would otherwise have had to make an exception for.
  `pedantic` is denied, and `pedantic` contains `missing_errors_doc` and `missing_panics_doc`, which demand
  a `/// # Errors` or `/// # Panics` section — the artefact ADR-0010 bans and `comment-check` then fails.
  Measured: those lints fire on *crate-reachable* items only. The same `pub fn … -> Result<_, _>` is an
  error inside `pub mod base;` and clean inside `mod base;`. So no lint is allowed, ADR-0010 stays as
  written, and the first ticket to write a fallible function (`Resolving Base when nobody names it`) has
  nothing to work around. If a later ticket genuinely needs a fallible item *in the public surface*, that
  is the moment the deny-list gets argued — with a real signature in the diff, in the PR that needs it.
- A placeholder slice directory carries a `mod.rs` holding a single newline. A zero-byte `.rs` file fails
  `cargo fmt --check`: rustfmt normalises an empty file to one newline and reports the difference.
- The client is a sibling of `src/`, not a workspace member: npm is not in this workspace, and the
  `[tools]` pin for node joins `mise.toml` with `frontend/`.

Measured against Arch Linux with no rustup: cargo and rustc 1.99.1, clippy 0.1.99, rustfmt 1.10.0.
