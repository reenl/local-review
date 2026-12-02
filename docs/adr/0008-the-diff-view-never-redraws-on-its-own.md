# The diff view never redraws on its own

A running **Review session** polls **Base** and **Head**, and the *only* thing it does when they move
is show a banner saying a newer **Diff version** is available. Nothing re-renders until the reviewer
clicks. Changing the ref pair is not an in-session change at all: the pair is fixed by the CLI
invocation, and the UI displays it rather than offering pickers.

Live updating is the obvious feature for a modern diff UI, which is exactly why it needs recording:
mid-sentence the code under a reviewer can change, half-typed comments can move or vanish, and the
review loses its own meaning. **Review comment**s already written are never repositioned (ADR-0004) and
become **Outdated** against the new version.

## Consequences

- A **Review session** can hold several numbered **Diff version**s, and each **Review comment** records
  the version it was written against — without that, "outdated" has no referent.
- Closing a tab does not end a session; other connected tabs keep it live, and the client reconnects
  instantly. Only three missed pings with no client connected ends it, as **Interrupted**.
