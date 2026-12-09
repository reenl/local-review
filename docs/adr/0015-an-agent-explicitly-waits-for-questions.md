# An agent explicitly waits for questions

For the planned discussion feature, the agent that opened the **Review session** explicitly waits
for questions through a separate CLI command. A wait returns all queued questions once work is
available so the agent can consider them together, send an **Agent reply** to each thread
separately, and wait again; a cursor allows it to resume without missing questions between calls.
There is no intentional batching delay; questions arriving during an answer join a later batch.
Emitting bytes on stdout alone does not ensure the agent's
runner resumes it, so the complete loop must be verified with the intended runner.

Final **Review** output remains Markdown. Live structured events belong to the separate waiting
command rather than being mixed into that document. This revisits ADR-0001's rejection of a second
machine-readable channel for a new purpose: discussion before the **Judgment**, rather than a
second serialization of the finished **Review**. ADR-0001 still describes the current implementation.

The agreed command shape is `review wait --session <SESSION> --after <CURSOR>` and
`review respond --session <SESSION> <THREADID> --question <QUESTIONID>`, with reply text read from
stdin. Separate question identifiers distinguish outstanding follow-ups in the same thread. The session
identifier is the printed localhost URL, passed explicitly to avoid ambiguity between concurrent
sessions. Questions include thread history, their original **Anchor** and quoted code where
applicable, and the exact **Diff version** the reviewer was viewing. Answers stay attached to that
context even if the reviewer later loads a newer version.

Unanswered questions remain recoverable after a listener disconnects while the **Review session**
is alive. Duplicate deliveries and repeated reply submissions must not create duplicate answers.
Persistence across a process restart is outside this feature's scope.

The first acceptance target is the project's Codex terminal workflow: launch, wait for a batch,
investigate, reply to individual questions, and wait again. **Ask agent** can queue questions
without a listener, with an inline waiting indication; the tool never launches a replacement agent.
