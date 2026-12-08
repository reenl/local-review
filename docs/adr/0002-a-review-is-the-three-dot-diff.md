# A Review is the three-dot diff between Base and Head

A **Review** covers `git diff base...head` — the tree at the merge base compared to **Head** — not
`base..head`. The whole point of the tool is that you review *the change you made*, and two-dot
does the opposite: it compares the current tips, so everything that landed on **Base** since you
branched appears in your review as reversed changes to code you never touched.

## Consequences

- Work merged into **Base** while you were reviewing never shows up as yours, and a **Head** that is
  behind **Base** still reviews cleanly.
- Our diff will not match what a user sees from `git diff base head` in a terminal. This is
  deliberate. The page identifies **Base**, **Head** and their commit IDs; it omits an explanatory
  merge-base sentence to keep the code view compact. The CLI reports the merge-base commit ID.
