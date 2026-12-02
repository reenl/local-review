# An Interrupted Review authorises no work

A **Review session** ends in exactly one of four **Outcome**s, and the exit code carries which:
**Approve** `0`, **Fix review comments** `10`, **Interrupted** `12` (no client connected for ~30s
after the first WebSocket), **Abandoned** `130` (no client ever connected, nothing recorded). The
**Outcome** is also stated in words on the first line of the output, because an exit code alone is
easy for an agent to misread. The output names the **Outcome** itself; the words *judgment* and
*outcome* never appear in it.

**Approve is the only act that authorises work** — filing tickets, shipping the change. **Interrupted**
submits every captured **Review comment** so no review work is lost, but no **Judgment** was taken: the
change is neither approved nor asked to be fixed, and the output says to run `review` again before
acting.

## Consequences

- An agent that reads nine comments in an Interrupted output must not treat them as **Fix review
  comments**. The wording exists to stop exactly that.
- What the first line says in words, and what the four **Outcome**s are called in code, belong to the
  ticket that implements them. Only the rule is fixed here.
- A dropped connection is recoverable rather than fatal: the client reconnects instantly, multiple
  tabs share one session, and closing a tab leaves the others live.
