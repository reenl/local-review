# Agent discussions

These are agreed requirements for a planned feature, not a description of current behavior.
The design is agreed; implementation is separate work.

## Discussion and feedback

Reviewers and the agent that opened the **Review session** converse in **Discussion thread**s.
**Ask agent** requests investigation and an answer using that agent's existing conversation
context. It does not authorise code changes. **Comment** records feedback for the eventual
**Judgment**; a reviewer can add one to an existing question's thread.

The agent explicitly waits for questions and sends replies through the CLI as described in
ADR-0015. The end-to-end loop must be verified with the intended agent runner.

One wait returns all queued questions for the agent to consider together; replies are submitted
to each thread separately. It returns immediately when work is available, without an intentional
batching delay. Questions arriving while the agent answers join a subsequent batch.
Each question includes its thread history, original **Anchor** and
quoted code where applicable, and the exact **Diff version** the reviewer was viewing. Loading a
newer version does not move the question or change which version its answer concerns.

Both CLI commands address the session explicitly through its printed localhost URL. Unanswered
questions survive listener disconnections while the session is alive, and retries must not
produce duplicate answers. Persistence across a process restart is outside this feature's scope.

A reviewer can ask follow-up questions in the same thread, including before an earlier answer
arrives. Each question has its own identifier, and every reply identifies both its thread and the
question it answers. Answering one question does not clear another question's waiting state.

The final Markdown includes discussion history, with questions and agent replies identified as
context. Only the reviewer's **Review comment**s become requested work under **Request Changes**.

## Interface

- Replace **Generic comment** with **Comment** in the generic field.
- Remove the separate **Save Generic comment** button. Submit the draft with either **Judgment**.
- Replace **Save Line comment** with **Comment**.
- Arrange the line editor actions as **Cancel**, flexible space, **Ask agent**, **Comment**.
- Place **Request Changes** and **Approve** beside each other in that order. **Request Changes**
  is the interface label for **Fix review comments**.
- Remove “Use a line number for feedback on code, or write a Generic comment below.”
- Remove the page's “Base guessed from refs/remotes/origin/HEAD.” notice.

Each pending question has an inline waiting indicator in its own thread. Failures are shown
there too. Waiting for or receiving an answer does not block navigation, writing feedback,
asking other questions, or taking a **Judgment**. Initial replies arrive as complete answers;
token-by-token rendering is deferred.

Review feedback, questions, and agent replies render as Markdown using the same rules: paragraphs,
emphasis, links, lists, blockquotes, fenced code blocks, and tables. Raw HTML displays as text.
Quoted code from the diff remains literal code.

**Ask agent** remains usable without a connected listener. Its question stays queued with an
inline “Waiting for agent to connect” indication. The tool does not launch another agent.

Either **Judgment** can end the **Review session** while answers are pending. Unanswered questions
are marked as unanswered and subsequent replies are refused.

## Acceptance and scope

The first supported workflow is this project's Codex terminal workflow: launch the **Review
session**, wait for a batch, investigate, reply to individual questions, then wait again. Verify
that complete loop before claiming support for other runners. Running the wait command must
return control to the agent when questions arrive without ending the **Review session**.

The CLI event encoding, cursor representation, and failure-reporting command details are
implementation choices within the agreed behavior. Tests must cover recovery without lost
questions or duplicate answers, multiple outstanding questions in one thread, and either
**Judgment** ending a session while questions are pending.

Automatic agent launch, code edits in response to **Ask agent**, token-by-token answers,
and persistence across process restarts are outside this feature's scope.
