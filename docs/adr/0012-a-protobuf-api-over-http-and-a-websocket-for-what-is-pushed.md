# A protobuf API over HTTP, and a WebSocket for what is pushed

The **Review session** speaks protobuf over two channels. Everything request/response — fetching a **Diff
version**, asking for something — is an API over HTTP whose bodies are protobuf messages. Everything that
has to arrive unprompted — the offer of a newer **Diff version** (ADR-0008) and the pings that decide
whether any client is still connected — is a WebSocket. One schema generates both sides; ADR-0006 fixed
the payload and never named the channel.

The WebSocket upgrade accepts the origin the tool itself served, and a handshake that carries no `Origin`
at all, because an agent or a test client sends none; every other origin is refused. A browser does not
apply CORS to a WebSocket handshake, so a **Review session** bound to localhost is reachable from any page
the reviewer happens to have open in another tab unless this server checks `Origin` itself — which RFC
6455 §10.2 tells the server to do, precisely because nothing else does. Measured on this machine: a page
on one port read the payload served by a **Review session** on another port through an unchecked
WebSocket, while the same page's `fetch` against that same port was blocked by the browser.

## Considered options

- **The WebSocket as the only channel, no API surface** — proposed while charting and written into the
  map's destination sentence. Rejected: it makes a response into a push. A **Diff version** is fetched,
  once, when the page opens, and making it a frame puts the bulk of the payload under tungstenite's frame
  limits — researched for a transport this decision does not use. The reason given for it, that inventing
  endpoints is protocol ceremony, argues against modelling REST resources and says nothing against
  protobuf bodies. It also never matched the plan already on the map: the client's assets are embedded in
  the binary and served over HTTP, so an HTTP surface has existed since *Embedding the frontend in the
  single binary*.
- **HTTP only, no WebSocket** — rejected: ADR-0008 ends a **Review session** after "three missed pings
  with no client connected", which is a claim about a channel that stays open. Restated as a polling
  timeout it fails on the reviewer's own browser, where a backgrounded tab has its timers throttled hard
  enough that a session would end while a second tab is still reading it.
- **A per-session token carried in the printed URL instead of checking `Origin`** — rejected: the URL is
  the line an agent reads off stdout, and making it a secret adds handling to every headless run to buy
  what an `Origin` check already gives against a browser. It would then have to be checked on the API as
  well as on the socket: the same protection, twice.

## Consequences

- The API's endpoints are named after glossary nouns, not after invented resources. What a client fetches
  is a **Diff version**. There is no versioned-path ceremony and no resource model to maintain.
- A request body that asks for something carries a content type a cross-origin page cannot send without a
  preflight, so the browser's own rules refuse an action fired from a page that is not the review's own.
  A read was already refused; this is the half that would not have been.
- The framing findings of *Protobuf codegen on both sides of the wire* — one protobuf message per
  WebSocket Binary frame, the limit that bites being the receiving side's `max_frame_size`, no
  fragmentation on send — now govern only what is pushed: an offer, a ping. The bulk **Diff version** is
  bounded by a size policy of ours instead, which is where an oversized file properly belongs: as a
  question about what the reviewer sees, not about how bytes reach them.
- The **protocol** slice owns both channels and the one schema behind them. Neither side assembles a
  message by hand (ADR-0006).
- The **session seam** test seam crosses both channels: it fetches the way the page fetches and connects
  the way the browser connects.
- ADR-0008's consequence about connected tabs and missed pings stays exactly as written. That consequence
  is why this ADR has two channels rather than one.

Measured on this machine with chromium headless against a WebSocket server and a page on a different
localhost port.
