# The diff view never redraws on its own

A running **Review session** polls **Base** and **Head**, and the *only* thing it does when they move
is offer “Reload code” in the action bar when a newer **Diff version** is available. The action sits
between the file tree toggle and the layout controls. It remains available until the reviewer clicks;
there is no dismiss action or navigation back to an older **Diff version**. Nothing re-renders until
the reviewer clicks. Changing the ref pair is not an in-session change at all: the pair is fixed by
the CLI invocation, and the UI displays it rather than offering pickers.

Live updating is the obvious feature for a modern diff UI, which is exactly why it needs recording:
mid-sentence the code under a reviewer can change, half-typed comments can move or vanish, and the
review loses its own meaning. **Review comment**s already written are never repositioned (ADR-0004) and
become **Outdated** against the new version.

## Consequences

- A **Review session** can hold several numbered **Diff version**s, and each **Review comment** records
  the version it was written against — without that, "outdated" has no referent.
- Saved **Line comment**s remain inline at supplied display coordinates when that location exists in
  the displayed **Diff version**. A changed quoted snippet is labelled **Outdated** and shown with
  its original quotation. Unchanged snippets remain saved without that label. A collapsible right
  sidebar lists all saved **Review comment**s with their file paths and original quotations,
  including **Line comment**s whose location is absent from the displayed diff.
  The sidebar opens when a reload leaves a **Line comment** without an inline location; it can also
  be opened from the action bar, immediately after the layout controls, and the review controls.
  These display decisions use the **Diff version** accepted by that client, never a merely offered version.
- **Line comment** cards are collapsible, headed “Comment on line” and the original line or range,
  with an optional **Outdated** label aligned to the right. Their author is shown as “User”. They
  omit repeated **Side**, saved-state, and **Diff version** metadata. Sidebar cards retain the file
  path and original quoted code for context without repeating that metadata. Original **Anchor**s and
  **Diff version**s remain recorded for review output.
- Closing a tab does not end a session; other connected tabs keep it live, and the client reconnects
  instantly. Only three missed pings with no client connected ends it, as **Interrupted**.
- Each open page has its own client record and accepted **Diff version** in the **Review session**.
  A socket reconnect reuses that record without fetching or replacing the displayed code or drafts.
  A page reload opens a new client record and restores the numbered version from tab-scoped
  `sessionStorage`; without a retained version it starts at the latest version. Separate pages have
  separate records even when the browser copies tab storage. Saved **Review comment**s belong to
  the session and are fetched again on reload; unsaved drafts remain in the open page only.
  Reload code records the newly accepted version on that same client and in tab storage before
  replacing its displayed code. Acceptance only moves forward, leaves other clients unchanged,
  and keeps the existing display and offer available if the request fails.
- Liveness pings are sent every five seconds. Only a pong matching the most recent ping answers it;
  other socket traffic does not. Three consecutive missed replies drop that socket. If another
  client is connected the session continues. A clean disconnect of the last client leaves three
  ping intervals (15 seconds) to reconnect; an already unresponsive last client has exhausted that
  allowance. Before the first socket connects there is no disconnect deadline.
- **Approve** and **Fix review comments** end the **Review session** while leaving its displayed
  **Diff version** open. File navigation and scroll position stay in place; saved **Line comment**s
  remain visible and become read-only. The popover closes, and the **Review** button becomes a
  noninteractive “Review complete” label with the same height and line height. Its title identifies
  the **Judgment**, so the reviewer can keep inspecting the code without an open completion popover.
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
  and selecting a file scrolls it below the header. After a **Judgment**, the popover is removed
  while the file tree and diff stay available. Saved **Generic comment**s remain read-only below
  the diff.
- The header presents **Base** ← **Head**, matching the direction in which the change would merge.
  Each ref name appears above its commit ID, with the arrow centered between the two stacks;
  the repeated Base/Head labels are omitted from file views. The merge-base explanation is omitted
  from the page; the diff computation remains ADR-0002's.
- Split and Unified layout controls are adjacent icon buttons in one group, with accessible labels
  and an indication of the active layout. File-header controls use centered alignment.
- Skipped code uses expandable context bars rather than dotted hunk dividers. Above/below controls
  reveal 20 supplied rows; an internal gap reveals 10 from each end. Gaps smaller than five rows
  expand automatically, and the divider disappears when no gap remains. Expansion is local to the
  tab and survives layout switches. All row coordinates still come from Rust (ADR-0006).
- Each file has an independent collapse control and a “Reviewed” checkbox. Checking it collapses
  the file; unchecking it reopens the file. Reopening a file through its header or the file tree
  preserves the checkmark. Collapse and check state remain local to the open tab and survive layout
  changes. Loading a new **Diff version** preserves both states for files with the same path, rename
  origin, and Base/Head contents. Changed or renamed files clear their checkmark and reopen; removed
  files lose their saved state.
- The diff starts side by side: **Base** on the left, **Head** on the right, with a Unified option.
  Alignment groups changed rows between context rows without deriving or changing their line
  numbers. Both layouts use the same **Anchor**s and show each saved **Line comment** on its **Side**.
- Code selection in the side-by-side layout stays on the **Side** where the drag begins, including
  when the selection is extended after releasing the pointer. Copying produces only selected code
  from that **Side**, without line numbers, change markers, or **Review comment**s. Syntax colors
  follow the supplied file text while red and green backgrounds distinguish removals and additions.
