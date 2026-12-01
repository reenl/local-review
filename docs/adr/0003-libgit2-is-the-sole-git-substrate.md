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
