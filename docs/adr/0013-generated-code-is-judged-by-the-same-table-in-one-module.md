# Generated code is judged by the same table, in exactly one module

The wire messages are generated from `proto/review.v1.proto` by `prost-build` on the Rust side and by
`ts-proto` on the client side, because ADR-0012 makes one schema the contract both sides read. The
generated Rust has to be inside the crate to be used, so it is `include!`d at `src/protocol/generated.rs`
and judged by the workspace lint table like every other module. It is not exempt from the gate; it is
compiled by it.

Generated output is not hand-editable, and two of the table's `pedantic` lints land on it for reasons no
author controls: prost emits fixed doc comments for an enum's `as_str_name` and `from_str_name` — the
words it uses trip `doc_markdown` — and those two methods are prost's own, which trip
`must_use_candidate`. Measured on `Side`, the only enum in the schema: five errors, three of one lint and
two of the other, all pointing into `OUT_DIR`. So `src/protocol/generated.rs` carries the repo's only
`#![allow]`, and it lists exactly those two lints.

## Considered options

- **Post-process prost's output in `build.rs` so it satisfies the table** — rejected: that is reaching
  around a code generator, which is the exemption boundary ADR-0010 already refused for comments, and it
  rewrites text that changes when prost changes.
- **Keep the generated module out of the judged workspace** — rejected: outside the workspace it stops
  inheriting the deny-list at all. That is an escape, not an exemption, and it is what ADR-0011 refuses
  for `tools/comment-check` for the same reason.
- **Hide `Side` from the crate's public surface so `must_use_candidate` stops firing** — measured: it
  moves the errors rather than removing them. `must_use_candidate` goes, `trivially_copy_pass_by_ref`
  arrives on the same two methods, and `doc_markdown` stays. It also hides a wire noun that `tests/`
  have to name to assert a row is Base-side.
- **`clippy.toml` `doc-valid-idents = ["ProtoBuf"]`** — rejected for now: it changes what hand-written
  docs are allowed to write, to serve text that only generated code writes. A module-scoped allow names
  the boundary it is protecting.
- **Model `Side` as something other than a protobuf enum** — rejected: the schema is the contract, and
  reshaping it to dodge a lint report is the tail wagging the dog.

## Consequences

- The allow list is measured against clippy's output, not inherited. A field added to the schema cannot
  add a lint to this file without this ADR being re-read: an `allow` here that clippy no longer needs is
  itself a finding.
- The boundary is one file, and the file's only content is the `include!`. A hand-written module wanting
  an allow is a new decision that reopens this ADR, exactly as ADR-0011 puts it: the moment the deny-list
  gets argued is the moment a real signature is in the diff.
- ADR-0010 still binds tracked code. prost's doc comments live in `OUT_DIR`, and `comment-check` reads
  tracked files, so generated docs are not a comment in a source file — and nothing generated is
  committed.
- The client's generated TypeScript is judged by the client's own ESLint config, which is the same
  posture: generated output is linted, not skipped, and `frontend/src/gen/` is gitignored rather than
  exempted.

Measured against Arch Linux with no rustup: cargo and rustc 1.99.1, clippy 0.1.99, prost-build 0.13.5.
