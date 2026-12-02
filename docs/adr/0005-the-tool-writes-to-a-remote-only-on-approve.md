# The tool writes to a remote only as part of Approve

Local Review exists so a change can be reviewed before anything is pushed. **Approve** is the one
and only act that touches a remote: it pushes **Head** to `origin` and hands the human GitHub's
compare URL so they write the title and description themselves. **Fix review comments** never
pushes, and nothing in the tool ever calls the GitHub API to open a pull request.

**Approve cannot fail.** The review is approved, the output is emitted, and the push is attempted —
its result is reported honestly in the **Outcome** line (`approved; branch pushed to origin`,
`approved; push refused (non-fast-forward)`, `approved; no remote configured`). We never force.

## Considered options

- **Creating the pull request through the API** — rejected: we would have to invent the title and
  body, and publish review feedback that was meant to stay between the human and the agent.
- **Never pushing at all** — rejected: the compare link is then useless, because a branch that exists
  only in a worktree has nothing to compare on GitHub.
