# Local Review

Reviewing a change while it is still local — before it is pushed, before a pull request
exists, and before anyone else has to see it.

## Language

**Review**:
A human's line-by-line judgment of the change between a **Base** and a **Head**, made in the
context of the files as they stand at **Head**.
_Avoid_: Code review, PR review, audit

**Review session**:
One sitting of a **Review** — opened by running the tool, ended by one **Outcome**.
_Avoid_: Run, instance, review window

**Base**:
The ref a change would be merged _into_ — the older, stable side of a **Review**.
_Avoid_: Target branch, main branch, upstream

**Head**:
The ref that carries the change under review.
_Avoid_: Source branch, feature branch, working branch

**Outcome**:
How a **Review session** ended: **Approve**, **Fix review comments**, **Interrupted** or **Abandoned**.
Only the two that are a **Judgment** decide what happens to the change.
_Avoid_: Result, status, exit code

**Judgment**:
The act a human takes to end a **Review session**: **Approve** or **Fix review comments**. A session can
also end with no **Judgment** at all — see **Abandoned** and **Interrupted**.
_Avoid_: Terminal act, Submit, finish, close, verdict

**Approve**:
A **Judgment** accepting the change as it stands: every **Review comment** becomes follow-up work rather
than a demand on this branch.
_Avoid_: Approve pull request, LGTM, merge, ship

**Fix review comments**:
A **Judgment** requiring the agent to revise **Head** before the change is acceptable.
_Avoid_: Fix comments, Request changes, reject, block

**Abandoned**:
A **Review session** that ended with no **Judgment** and no **Review comment**: nobody reviewed it.
_Avoid_: Cancelled, timed out

**Interrupted**:
A **Review session** ended by a lost connection rather than a **Judgment**. Its **Review comment**s are
recorded, but no **Judgment** was taken — the change is neither accepted nor sent back for revision.
_Avoid_: Disconnected, dropped, abandoned

**Anchor**:
The coordinates a **Review comment** is attached to: a file path, a **Side**, and a line range on that
**Side**. An anchor is never moved once written.
_Avoid_: Position, target, location

**Side**:
One half of a file in a diff — the **Base** side (code as it was) or the **Head** side (code as it
is now).
_Avoid_: Left/right pane, old/new column

**Diff version**:
A recorded state of a **Review**'s diff within its **Review session**, numbered from the first
rendering onward. A **Review comment** belongs to the version it was written against.
_Avoid_: Revision, snapshot, patch set

**Outdated**:
A state of a **Review comment**, not a kind of it: the code it was anchored to no longer matches the
current diff — because the line moved, was deleted, or the commit it was written against was
superseded.
_Avoid_: Stale, orphaned, resolved

**Review comment**:
A reviewer's note recorded during a **Review session**. Three kinds: **Line comment**, **File
comment**, **Generic comment**.
_Avoid_: Comment, Annotation, note, remark, feedback

Bare **Comment** is not this repo's word for a reviewer's note: the word belongs to a source comment,
which ADR-0010 bans. Name the kind, or say **Review comment**.

**Line comment**:
A **Review comment** attached to a range of consecutive lines on one side of a file — the **Head** side
(current code) or the **Base** side (code the change removed).
_Avoid_: Inline comment, diff comment

**File comment**:
A **Review comment** about a file as a whole, with no line range.
_Avoid_: File-level review

**Generic comment**:
A **Review comment** about the **Review** itself, with no file and no line.
_Avoid_: Review comment, General comment, summary comment, Global comment

**Discussion thread**:
A conversation within a **Review session**, containing a reviewer's question or **Review comment**
and the replies to it.
_Avoid_: Review comment, chat

**Agent question**:
A question in a **Discussion thread** addressed to the agent that opened the **Review session**.
It requests an answer rather than a change to **Head**.
_Avoid_: Review comment, change request

**Agent reply**:
An answer from the agent in a **Discussion thread**.
_Avoid_: Review comment, Judgment
