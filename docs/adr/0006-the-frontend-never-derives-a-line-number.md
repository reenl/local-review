# The frontend never derives a line number

Rust computes the diff and every line number, and sends the frontend a protobuf payload: files, hunks,
`old_line`/`new_line` per row, **Side**, and both file texts for syntax highlighting and quotation.
Skipped context is also supplied as numbered rows grouped before each hunk and after the last hunk.
Vue reveals those rows on demand; it never reconstructs their coordinates from the file texts. Vue
renders. It does not parse a patch, and it does not diff two texts.

Line numbers are the identity of an **Anchor**. If the browser derived them independently, the server
and the client could disagree about what line 42 is — and every **Review comment**, every **Outdated**
judgment and every line of the review output inherits that disagreement. We'd rather have one place
that decides.

## Considered options

- **Hand-rolled client-side diff machinery in the browser** — a patch-text parser plus two-column
  diff-table components, the shape you need when the server ships raw patch text over HTTP. Rejected:
  under libgit2 the diff arrives structured already, so such a parser would be solving a problem this
  tool does not have. Two-column diff rendering as a *layout* is fine to imitate; no code is copied in.
