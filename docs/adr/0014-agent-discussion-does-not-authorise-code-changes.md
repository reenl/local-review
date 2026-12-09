# Agent discussion does not authorise code changes

For the planned discussion feature, **Ask agent** addresses the agent that opened the **Review
session**, retaining its conversation context. It authorises investigation and an **Agent reply**
in the **Discussion thread**; revisions to **Head** wait for **Fix review comments**. A question
such as “Why is this synchronous?” must not silently become a requirement to make it asynchronous.

**Comment** records a **Review comment** for the eventual **Judgment**. An **Agent question** alone
does not become work to fix. Starting a separate agent was rejected for this feature because it
would require another context and configuration path.

The planned interface labels are **Request Changes** for **Fix review comments**, **Approve** for
**Approve**, and **Comment** for posting a **Review comment**. These shorter interface labels do
not rename the domain concepts.

A reviewer can add a **Review comment** to an existing question's **Discussion thread** to turn
the discussion into actionable feedback. Questions and **Agent reply**s stay visible but do not
automatically become requirements to revise **Head**.

Either **Judgment** remains available while questions are unanswered. Taking it ends the
**Review session**, marks unanswered questions as unanswered, and refuses subsequent replies.
