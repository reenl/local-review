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
- Each open page has its own client record and accepted **Diff version** in the **Review session**.
  A socket reconnect reuses that record without fetching or replacing the displayed code or drafts.
  A page reload opens a new client record and restores the numbered version from tab-scoped
  `sessionStorage`; without a retained version it starts at the latest version. Separate pages have
  separate records even when the browser copies tab storage. Saved **Review comment**s belong to
  the session and are fetched again on reload; unsaved drafts remain in the open page only.
- Liveness pings are sent every five seconds. Only a pong matching the most recent ping answers it;
  other socket traffic does not. Three consecutive missed replies drop that socket. If another
  client is connected the session continues. A clean disconnect of the last client leaves three
  ping intervals (15 seconds) to reconnect; an already unresponsive last client has exhausted that
  allowance. Before the first socket connects there is no disconnect deadline.
- **Approve** and **Fix review comments** end the **Review session** while leaving its displayed
  **Diff version** open. File navigation and scroll position stay in place; saved **Review comment**s
  remain visible and become read-only. The review controls become a compact **Outcome** confirmation
  within the existing page, so the reviewer can keep inspecting the code after taking a **Judgment**.
- This finished view lives only in the open tab. The CLI writes the review output and exits normally;
  the page stops reconnecting, and refreshing it after exit is not supported. Keeping the view open
  does not keep the **Review session** active or allow its **Judgment** to change.
- The **Review** fills the browser width. The compact header stays visible while scrolling and
  displays **Base**, **Head**, and the **Diff version**. The file tree sits beside the code column;
  a toolbar above the code places the tree toggle at its left edge and layout controls at its right
  edge. Hiding the tree gives the code its width back; reopening it preserves the filter and expanded
  folders.
  Its **Review** button opens the review controls
  in a popover anchored below the button, keeping the code interactive. Escape or an outside click
  dismisses it while preserving drafts. Changed files appear in a
  collapsible folder tree on the left. Filtering that tree narrows navigation without hiding code,
  and selecting a file scrolls it below the header. After a **Judgment**, the popover shows the
  **Outcome** and saved **Review comment**s while the file tree and diff stay available.
- The diff starts side by side: **Base** on the left, **Head** on the right, with a Unified option.
  Alignment groups changed rows between context rows without deriving or changing their line
  numbers. Both layouts use the same **Anchor**s and show each saved **Line comment** on its **Side**.
- Code selection in the side-by-side layout stays on the **Side** where the drag begins, including
  when the selection is extended after releasing the pointer. Copying produces only selected code
  from that **Side**, without line numbers, change markers, or **Review comment**s. Syntax colors
  follow the supplied file text while red and green backgrounds distinguish removals and additions.
