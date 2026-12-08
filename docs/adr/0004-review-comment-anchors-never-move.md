# Review comment anchors never move

A **Review comment** keeps the **Anchor** it was written with for its entire life: path, **Side**, and a
line range on that **Side**, plus a frozen quoted snippet of the code it was written against. When a
**Diff version** changes, we keep both the original coordinates and a recomputed current position for
display, and flag the review comment **Outdated**. No code path ever rewrites an anchor.

We copied GitHub's model and rejected GitLab's. GitLab runs a *position tracer* that follows a
commented line through later diffs — across renames and re-created files — and only marks a comment
outdated when it can't find the line. That is a subsystem of its own, and it fights the rule this
tool exists to honour: the reviewer's screen never changes underneath them unless they ask for it.

## Consequences

- A **Review comment** is readable with no file on disk. It can be anchored to the **Base** side of a line
  that no longer exists, in a file the change deleted entirely.
- Outdatedness is decided by comparing the quoted snippet against the newest **Diff version**, which
  is a known-weak test: identical text at the same position (a stray `}`, repeated boilerplate) can
  leave an outdated comment unflagged. We accept *missing a flag* over *silently moving a comment to
  the wrong place*.

- Display coordinates and **Outdated** state are computed in Rust for the client's accepted
  **Diff version**, separately from the original **Anchor**. The same path, **Side**, and line range
  can display the **Line comment** inline when those supplied rows exist. Changed text keeps the
  original quotation visible beside the **Outdated** label. Missing rows or files have no inline
  display coordinates and remain readable in the review sidebar. There is no search for a similar
  snippet elsewhere in the file and no automatic **Anchor** relocation.
