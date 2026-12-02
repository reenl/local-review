# Code standards are enforced by tooling, and source comments are banned

A standard in this repo is whatever a program fails on. The one that matters most is that the source
carries no comments.

## No source comments

No comments of any kind in source: not `//`, not `///`, not `//!`, not `/* … */`, not `<!-- -->`. What a
thing **does** is its signature; **how** it does it is the code; **why** it does it is an ADR.

The trade-off is real and one-sided. The prevailing convention for code written with LLMs — narrate
everything, the model and the reader both need telling — buys explanation at the price of a second,
unmaintainable copy of the code. A comment is the only artefact in this repo that can disagree with the
code beside it and still pass every check. We would rather a reader had to make the code self-evident
than let it be explained by prose that nothing keeps honest.

A justification a comment would have carried has to live somewhere the build can check: a name, a type,
a lint reason, a test named after the behaviour it proves, or an ADR.

## The gate is the standard

A standard that is written down and not enforced is a reviewer's memory, and a reviewer's memory fails
silently. Agents typing into this repo do not read a document first; they run a build. So every standard
is a program in the repo — `mise.toml` tasks, the `[workspace.lints.clippy]` deny-list in the root
`Cargo.toml`, `rustfmt.toml`, `tools/comment-check`, `.githooks/`, `.github/workflows/check.yml` — and
`docs/standards.md` says how to use them, nothing else. Why a standard is the way it is belongs in an
ADR, including this one.

`mise run check` is the only definition of green: a task in this repo's `mise.toml`, not a global thing.
CI installs mise and runs that task and no cargo command of its own. A pre-commit hook runs `lint`, a
pre-push hook runs `check`. A step that needs code which does not exist yet is absent from the graph
until the ticket that creates that code adds it, so a gate is never green by omission — and the gate
names the crates it judges (`--workspace`) rather than leaving the selection to cargo, because cargo's
selection is set to favour the application (ADR-0011).

## Considered options

- **Doc comments allowed, line comments banned** — rejected: `///` is the same artefact with better
  press. It rots identically, and it would mean a rule with an exception on day one.
- **Heavy narration, the LLM-tool convention** — rejected: it makes the comment the authority and the
  code the illustration, in a tool whose whole purpose is that the human reads the code.
- **`clippy::missing_docs_in_private_items` as a marker of seriousness** — rejected: it is the exact
  inverse of the rule, and it is switched off in the deny-list for that reason.
- **`clippy::missing_errors_doc` and `clippy::missing_panics_doc` left on** — rejected: they are the same
  inverse, and the collision it produces is not hypothetical. `pedantic` is denied, so the first
  `pub fn … -> Result<_, _>` in a crate with a public API fails clippy until it carries a `/// # Errors`
  section — which `comment-check` then fails as source comments. Measured both ways on the scaffold:
  `docs for function returning Result missing # Errors section` with no doc, and `1 source comment(s)`
  with the doc it asked for. A public function returning `Result` is what this repo's error standard
  demands, so the deadlock lands on the first ticket that obeys it. Because Cargo refuses a per-crate
  `[lints.clippy]` next to `[lints] workspace = true`, the only place to break it is the shared table,
  where both now sit allowed beside `missing_docs_in_private_items`.
- **A `grep`/`awk` scanner for comments** — rejected: `//` appears inside string literals this tool will
  build constantly (`https://github.com/…/compare…`), so a textual scan either false-positives on real
  code or grows exceptions, which is the thing being banned. `tools/comment-check` uses `rustc_lexer`,
  rustc's own lexer, which reports comments as tokens.
- **A dylint or `cargo-lints` lint inside clippy** — rejected for a machine reason, not a design one: both
  compile against rustc's internal crates, and `rustc-dev` is not packaged for Arch Linux (repo: not
  found; AUR: 404) while this box has no rustup. If the toolchain story changes, a clippy-side lint is
  the upgrade path and nothing about the rule has to change for it.
- **A prose standards document, enforced in review** — rejected: enforced by whoever remembers, and not
  enforceable against an agent at all.
- **A workflow running the cargo steps directly**, the house convention in `~/Projects/docker-dns` —
  rejected: two copies of the rules, CI's and the contributors', and they drift.
- **A lint table per crate** — rejected, and blocked anyway: Cargo refuses `[lints] workspace = true`
  alongside a local `[lints.clippy]` table (`cannot override workspace.lints in lints`), so a crate
  cannot soften the gate for itself. Inheritance is structural rather than a convention.
- **Suppressing `print_stdout` at the output boundary with `#[allow]`** — rejected in favour of zero
  exceptions. `print_stdout` and `print_stderr` are denied everywhere, `tools/comment-check` included;
  the sanctioned way to reach a process stream is a handle in a named transport module — `src/output.rs`
  for the application, and the gate tools themselves. Grep for `io::stdout` and `io::stderr` and you have
  the complete list of places this program speaks.
- **Denying `arithmetic_side_effects`** — rejected on measurement: it produced 6 errors in the 60-line
  `comment-check` tool (`found += 1`, `offset += token.len`) before the deny-list was committed, and the
  diff walker is exactly that shape. Its warning is real but is not this product's risk — line counts are
  bounded by file size, and the failure that matters is off-by-*one*, which no lint detects. Line maths is
  guarded by integration tests named after glossary behaviour. Revisit if a genuine overflow case appears.

## Consequences

- A function that needs explaining is a function whose name or shape is wrong. The fix is a rename, a
  smaller function, a type that carries the meaning, or an ADR.
- A fallible public function is explained by its signature: the `Result` is the narration, and the panic
  paths worth documenting are the ones `unwrap_used`, `expect_used` and `indexing_slicing` already deny.
  Where clippy wants a reason for a value that must be used, `#[must_use = "…"]` carries it — a lint
  reason is one of the places this ADR says a justification belongs — and clippy itself refuses the bare
  `#[must_use]` on a `Result` as redundant.
- Generated code is never committed — protobuf Rust lands in `OUT_DIR`, the client's generated TypeScript
  in gitignored `frontend/src/gen/` — so the no-comment rule never has to reach around a code generator,
  and there is no exemption boundary to maintain. ESLint and prettier traverse the disk rather than git,
  so those paths are ignored explicitly when the client exists.
- Adding a check means editing `mise.toml`, not a document. A standard that cannot be expressed as a step
  is not adopted.
- Enforcement is language-native wherever a native mechanism exists: prettier for client formatting, a
  local ESLint rule because ESLint ships no built-in `no-comments` (checked on 9.39.5 and 10.16.0), a
  separate step for `<!--` because `vue-eslint-parser` discards template comments entirely — neither
  `ast.comments` nor a node, probed against `eslint-plugin-vue` 10.13.0 — and rustc's own lexer for Rust.
- Denying a lint group and an individual lint at the same priority is a hard error (`lint group all has
  the same priority (0) as a lint`), so the groups sit at `priority = -1` and the individual denies
  override them. Anyone editing the deny-list hits this immediately.
- Reviewers of this repo's code will find no narration in it. That is the intended reading experience,
  not an oversight to be reported.

Measured against Arch Linux with no rustup: rustc and cargo 1.99.1, clippy 0.1.99, rustfmt 1.10.0, mise
2026.11.0 (`mise-action` v5.5.0), node 26.13.0 and npm 11.20.0 via mise, `rustc_lexer` 0.1.0.
Nightly-only rustfmt options are unavailable and must never appear in `rustfmt.toml`.
