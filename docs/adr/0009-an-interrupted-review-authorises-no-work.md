# An Interrupted Review authorises no work

A **Review** ends in exactly one of four ways, and the exit code carries which: **Approve** `0`,
**Fix comments** `10`, **Interrupted** `12` (no client connected for ~30s after the first WebSocket),
**Abandoned** `130` (no client ever connected, nothing recorded). Every outcome is also stated in
words on the first line of the output, because an exit code alone is easy for an agent to misread.

**Approve is the only act that authorises work** — filing tickets, shipping the change. **Interrupted**
submits every captured **Review comment** so no review work is lost, but it carries no verdict: the
change is neither approved nor asked to be fixed, and the output says to run `review` again before
acting.

## Consequences

- An agent that reads nine comments in an Interrupted output must not treat them as **Fix comments**.
  The wording exists to stop exactly that.
- A dropped connection is recoverable rather than fatal: the client reconnects instantly, multiple
  tabs share one session, and closing a tab leaves the others live.
