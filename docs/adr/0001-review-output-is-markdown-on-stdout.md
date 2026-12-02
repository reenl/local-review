# Review output is markdown on stdout, with no machine format

A finished **Review** is a document, not a data set: it is written to stdout as markdown and copied
to the session store, and `--out <path>` can write it elsewhere. We rejected JSON (and any second
machine-readable channel) because the consumer is an agent reading prose, and a second format would
mean every **Review comment** shape has to be kept in sync in two serialisations forever.

The consequence is that the markdown *is* the contract: structure (outcome line, counts, comments
grouped by file with **Side**, line range and **Outdated** flagged inline) has to stay stable enough
to read reliably, even though nothing enforces it.

## Considered options

- **JSON envelope** — reliable to parse, rejected: the reader is an LLM, not a parser, and the human
  runs this by hand too.
- **JSON flag alongside markdown** — rejected: two contracts, one drift.
