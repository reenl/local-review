# No source comments

No comments of any kind in source: not `//`, not `///`, not `//!`, not `/* … */`, not `<!-- -->`.
What a thing **does** is its signature; **how** it does it is the code; **why** it does it is an ADR.

The trade-off is real and one-sided. The prevailing convention for code written with LLMs — narrate
everything, the model and the reader both need telling — buys explanation at the price of a second,
unmaintainable copy of the code. A comment is the only artefact in this repo that can disagree with
the code beside it and still pass every check. We would rather a reader had to make the code
self-evident than let it be explained by prose that nothing keeps honest.

`docs/standards.md` holds the mechanism. `comment-check` fails the build on a Rust comment using
rustc's own lexer; a local ESLint rule fails it on a TypeScript or Vue one; a gate step fails it on
`<!--` in a Vue template or HTML file. There is no path allowlist, no suppression directive and no
override: the scope is the files git tracks, so generated and vendored code is outside the repo
rather than exempted inside it.

## Considered options

- **Doc comments allowed, line comments banned** — rejected: `///` is the same artefact with better
  press. It rots identically, and it would mean a rule with an exception on day one.
- **Heavy narration, the LLM-tool convention** — rejected: it makes the comment the authority and the
  code the illustration, in a tool whose whole purpose is that the human reads the code.
- **`clippy::missing_docs_in_private_items` as a marker of seriousness** — rejected: it is the exact
  inverse of this rule, and it is switched off in the deny-list for that reason.
- **A dylint or `cargo-lints` lint inside clippy** — rejected for a machine reason, not a design one:
  both compile against rustc's internal crates, and `rustc-dev` is not packaged for Arch Linux
  (repo: not found; AUR: 404) while this box has no rustup. `rustc_lexer` is rustc's own front end and
  the only part of it available here. If the toolchain story changes, a clippy-side lint is the
  upgrade path and nothing in the rule has to change for it.
- **A `grep`/`awk` scanner** — rejected: `//` appears inside string literals this tool will build
  constantly (`https://github.com/…/compare…`), so a textual scan either false-positives on real code
  or gains exceptions, which is the thing being banned.

## Consequences

- A function that needs explaining is a function whose name or shape is wrong. The fix is a rename, a
  smaller function, a type that carries the meaning, or an ADR.
- Justification a comment would have carried has to live somewhere the build can check: a lint reason
  attribute, a test named after the behaviour it proves, or an ADR.
- Generated code is never committed (protobuf Rust lands in `OUT_DIR`, the client's generated
  TypeScript in a gitignored directory), so this rule never has to reach around a code generator.
- Reviewers of this repo's code will find no narration in it. That is the intended reading experience,
  not an oversight to be reported.
