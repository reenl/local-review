# The application is one crate, and the other crate is the gate

`crates/review` is the whole application. Every domain slice is a module inside it, and a slice does not
get its own crate. The workspace has two members: the application, and `tools/comment-check`.

A crate boundary costs a manifest, a compile seam and a `[lints] workspace = true` stanza, and buys a
hard boundary plus independent versioning. Nothing in this product needs either — no slice is reused by
another program, and nothing here crosses a process boundary. The boundaries that do matter are module
visibility: `mod git` private inside the slice that owns the diff is unreachable from every other
module, which is what the standard's `git.rs` rule leans on. Splitting slices into crates would make that
boundary a directory of manifests rather than a keyword, and buy protection the crate boundary does not
add.

The one crate boundary this product does need is between the code being judged and the thing that judges
it. `tools/comment-check` has to compile and run *before* it can read the application, so it cannot live
inside it; and it must not link against what it judges, so it cannot be a module of it either. That is
the whole argument for the workspace existing.

## Considered options

- **One crate per slice** (`crates/review-diff`, `crates/review-session`, …) — rejected: an abstraction
  with a manifest, a version and a compile seam, with a single call site, which the standard rejects at
  module size and rejects the same way at crate size. The boundary it would buy is one `mod` already
  draws: `git2` reachable only through the slice that owns the diff is held by privacy inside a crate,
  and a crate edge enforces the same thing no better, at the cost of a manifest per slice.
- **The application at the workspace root**, with `Cargo.toml` carrying `[package] name = "review"`
  beside `[workspace.lints.clippy]` — rejected: the root manifest is the table that judges every crate,
  including itself, and it is the file a ticket edits when a *standard* changes. Making it also the
  application's manifest means a ticket about the diff and a ticket about the gate edit the same file for
  different reasons. A virtual root keeps the deny-list on neutral ground.
- **No `default-members`, and `cargo run -p review` instead** — rejected: in a virtual workspace with two
  binaries a bare `cargo run` is an error — `cargo run could not determine which binary to run`, with
  both names listed — and the destination of this work is the bare command. `-p review` is a fact every
  human and every agent would carry for the life of the repo.
- **`default-run`** — rejected: it chooses between the binaries *of one package*, and cannot
  disambiguate across workspace members.

## Consequences

- `default-members = ["crates/review"]` makes a bare `cargo run`, `cargo build` or `cargo test` at the
  root mean the application and nothing else. Measured with two members: bare `cargo clippy
  --all-targets` prints `Checking review` and stops without ever compiling `comment-check`, and a bare
  `cargo test` does the same. Clippy is where it bites — `tools/comment-check` is the only crate here
  with real code in it — so the gate's own commands name what they judge: `cargo clippy --locked
  --workspace --all-targets -- -D warnings` and `cargo test --locked --workspace`. A gate that left the
  selection to cargo would be green for the application while `tools/` went unjudged, which ADR-0010
  forbids. `cargo fmt` selects every member by itself and needs no flag.
- Every member inherits the deny-list structurally, which is what makes a second crate safe to have: the
  mechanism, and why no crate can soften the table for itself, are in ADR-0010.
- A slice is a directory under `crates/review/src/` named after a glossary noun. A second application
  crate is a decision that reopens this ADR, not a `mkdir`. This ADR settles how many crates there are;
  it does not settle which nouns the slices are named after, which is the glossary's job and the job of
  the ticket that first needs the thing.
- The slices are `pub` in `crates/review`'s lib target and `main.rs` is a thin consumer of that lib,
  because the integration tests the standards put in `crates/review/tests/` reach a slice exactly the way
  any other consumer would. A slice's own plumbing stays private: `mod git` inside the slice, never
  `pub mod git`.
- A placeholder slice directory carries a `mod.rs` holding a single newline. A zero-byte `.rs` file fails
  `cargo fmt --check`: rustfmt normalises an empty file to one newline and reports the difference.
- The client is a sibling of `crates/`, not a workspace member: npm is not in this workspace, and the
  `[tools]` pin for node joins `mise.toml` with `frontend/`.

Measured against Arch Linux with no rustup: cargo and rustc 1.99.1, clippy 0.1.99, rustfmt 1.10.0.
