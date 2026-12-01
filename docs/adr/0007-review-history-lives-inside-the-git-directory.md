# Review history lives inside the git directory

Sessions are stored in `$(git rev-parse --git-common-dir)/local-review/` — the main clone's `.git`
directory — as SQLite, keeping the last 20 sessions.

This is the only location that satisfies the worktree requirement for free: every linked worktree
shares the main clone's git directory, so reviews from a worktree land in one place instead of being
duplicated per worktree. It is also invisible to git — never shown by `git status`, never committed,
never needs an ignore entry. A global gitignore cannot be assumed on whatever machine this runs on,
and writing an ignore line into somebody else's repository to hide our own history is a bad trade.

## Considered options

- **`<repo root>/.local-review/`** — visible in the working tree, and needs a gitignore entry that
can't be assumed to exist.
- **`~/.local/share/local-review/`, keyed by repo path** — touches no repo at all, but a renamed or
  deleted repo strands its history, and a worktree looks like a different repo.
