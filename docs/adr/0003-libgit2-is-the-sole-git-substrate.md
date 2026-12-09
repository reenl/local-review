# libgit2 is the sole git substrate

We read repositories, resolve refs and compute diffs through libgit2 (`git2`), not by shelling out to
the `git` CLI. The reason is interfaces: ref resolution, tree diffs, rename detection and merge bases
are calls with types, rather than text we have to parse and wrap.

## Considered options

- **Shelling out to `git`** — byte-exact with what the user sees in a terminal, no C tooling, and no
  dependency on a library's version. Rejected: every capability we need (merge base, rename detection,
  per-file diff, blob reads for context expansion) becomes string parsing over output we don't control.

## Consequences

- "Default branch" is not a git concept, so we implement the resolution ourselves:
  `refs/remotes/origin/HEAD` → `init.defaultBranch` → `main` → `master`.
- Our rendering of a diff is ours. Where it disagrees with the `git` CLI (rename detection, hunk
  splitting), ours is authoritative inside this tool. See ADR-0002.
- The product stays a single binary: libgit2 links against a system copy where one is available, and
  is vendored for portability.

## Rename detection in a Review

The tree diff uses three context lines and one similarity pass: renames only, with an explicit 50%
similarity threshold and a limit of 200 candidate sources examined per file. Copies, copies from
unmodified files and rewrite splitting are not enabled. These pin the libgit2 defaults the first
Review used rather than making repository configuration decide how a file appears.

An identical move can match by blob identity without rendering every line as removed and added.
Inexact rename detection adds content comparison work after the tree diff: in the worst case the
candidate search compares deleted sources against added destinations, with content size affecting
each comparison. The per-file source limit bounds that search; it is not a global 200-comparison
budget or a wall-clock guarantee. Three context lines limit displayed context, not similarity work.

We accept missed renames when similarity is below 50% or the candidate search is limited. Such a move
reviews as a deletion plus an addition, each with its own Side and coordinates. Raising the threshold
would miss more edited moves; expanding the source search or enabling copies would cost more work.
We keep the bounded, rename-only pass and show the deltas it produces, rather than pairing files by a
second heuristic in the page. Session seam tests protect both a 900-line move arriving as one file and
an undetected move arriving as a deletion plus an addition (#18).
