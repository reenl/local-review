# Review threads preserve their original context

A **Review thread** starts with a **Review comment** and appends ordered **Reply** messages. Replies
share the original context rather than creating new **Anchor**s, so reloading code or moving between
inline and sidebar views cannot detach the discussion. Rust assigns stable identifiers and the
“User” author label; this local Review has no account or identity setup.

**Resolved** means the discussion is addressed, independently of **Outdated** and **Judgment**.
Resolving keeps the original message and replies, collapses the thread, and offers Reopen. A reply
requires an open thread. A drafted Reply is saved before Resolve or Judgment; a failed save preserves
the draft and prevents those actions. Judgment makes message and resolution actions read-only while
leaving the discussion collapsible.

The final Review output retains resolved threads in a separate history section, so they are not work
requested by **Fix review comments**. That Judgment requires at least one unresolved Review thread.
**Approve** remains available after every thread has been resolved.
