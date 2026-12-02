# Protobuf codegen on both sides of the wire

Research note for [reenl/local-review#5](https://github.com/reenl/local-review/issues/5).
Mapped from [#1](https://github.com/reenl/local-review/issues/1). Resolved via the `research` skill;
findings are primary-source facts, the decision is left to the maintainer.

**Location of this note.** The repo has no convention for research notes (only `docs/adr/` and
`docs/agents/`), so this file creates one at `docs/research/`. Nothing else in the tree is touched,
and this branch is a throwaway asset that is never merged.

Everything below was measured on this machine (Arch, no rustup) or fetched from the owning project's
own docs/source. Scratch work lives in `/tmp` — never in the repo — and the reproduction recipes are
in §7.

## Measured environment

| Thing | Version | How verified |
| --- | --- | --- |
| rustc / cargo | 1.99.1 (`Arch Linux rust 1:1.99.1-1`), **stable only, no rustup** | `rustc --version`, `cargo --version` |
| clippy | 0.1.99 (ships with the same `rust` package) | `cargo clippy --version` |
| rustfmt | 1.10.0 | `rustfmt --version` |
| protoc | **36.1** (`libprotoc 36.1`), Arch `protobuf` package | `protoc --version` |
| node / npm | 26.13.0 / 11.20.0 via mise | `node --version`, `npm --version` |
| crates cached locally | `prost`/`prost-build`/`prost-types` 0.13.5, `tungstenite` 0.28.0, `axum` 0.8.9 | `ls ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/` |
| crates.io latest | prost / prost-build / prost-types **0.14.6** (2026-11-12); tungstenite and tokio-tungstenite **0.30.0** (2026-07-11); axum 0.8.9 | `curl -A '<ua>' https://crates.io/api/v1/crates/<name>` — note the API returns 403 without a `User-Agent` header |
| npm latest | **ts-proto 2.23.11** (2026-11-30), **@bufbuild/protobuf 2.17.0** + **@bufbuild/protoc-gen-es 2.17.0** (2026-11-05), @bufbuild/buf 1.75.0, typescript 7.0.2 | `curl https://registry.npmjs.org/<pkg>` → `dist-tags` |

## 1. Rust side

### 1.1 What prost-build actually needs

`prost-build` 0.13.5 **ships no protoc and vendors nothing**. Read directly from
`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/prost-build-0.13.5/`:

- `Cargo.toml`: features are `default = ["format"]` (`format = dep:prettyplease + dep:syn`) and
  `cleanup-markdown`. Dependencies are heck, itertools, log, multimap, once_cell, petgraph, prost,
  prost-types, regex, tempfile. **No protoc-providing dependency of any kind.** Same for the current
  0.14.6 (`https://crates.io/api/v1/crates/prost-build/0.14.6/dependencies`).
- `src/config.rs:1251-1255` — `protoc_from_env()` reads the **`PROTOC`** environment variable, and
  falls back to the bare name `protoc`, i.e. `PATH`. `src/config.rs:1194` wires that into
  `Config::default()`. There is **no `PROTOC_BIN` and no `PROTOC_VERSION`** in prost-build
  (`grep -rn "PROTOC_BIN\|PROTOC_VERSION"` → zero hits). `PROTOC_INCLUDE` (`src/config.rs:1258-1273`)
  only appends a trailing `-I` and **panics** on a bad value.
- Precedence: `Config::protoc_executable()` (`src/config.rs:745`) > `PROTOC` > `protoc` on `PATH`.
- If protoc is absent, `compile_protos` fails with the composed message at
  `src/config.rs:1231-1247`: "Could not find `protoc`. If `protoc` is installed, try setting the
  `PROTOC` environment variable …" plus an OS hint.
- Invocation shape (`src/config.rs:921-957`): `protoc --include_imports [--include_source_info]
  -o <temp descriptor set> -I <includes…> [protoc_args…] <protos…>`. prost-build then decodes the
  `FileDescriptorSet` with prost itself and generates Rust itself (`src/code_generator.rs`) — there
  is **no `--rust_out` and no external `protoc-gen-rust` plugin** (`grep -rn "rust_out"` → 0 hits).
- Formatting is `prettyplease` under the default `format` feature (`src/config.rs:1129-1135`), not
  rustfmt. `Config::out_dir` defaults to `OUT_DIR` (`src/config.rs:633-642`).
- Design intent, in the crate's own docs: "prost-build is designed to be used for build-time code
  generation as part of a Cargo build-script", `compile_protos` "should be called in a project's
  `build.rs`" (`src/lib.rs:5-6`, `:213`). The documented pattern is
  `include!(concat!(env!("OUT_DIR"), "/snazzy.items.rs"))` (`src/lib.rs:47-70`).
- prost-build **emits no `rerun-if-changed` directives**; the source carries the open TODO at
  `src/config.rs:1027-1030`.

**Verified empirically here:** a `build.rs` calling `prost_build::compile_protos` built and generated
`review.v1.rs` against the system `protoc` 36.1 with no `PROTOC` set and no vendoring
(`/tmp/prost-scratch`, `cargo build` → OK). So on this machine the "does it need a system protoc?"
answer is *yes, and it is already satisfied*.

### 1.2 Documented minimum protoc version, and the `buf` question

- **No prost primary source documents a minimum protoc version.** docs.rs for 0.13.5 and for latest
  0.14.6 (`https://docs.rs/prost-build/0.13.5/prost_build/`, § "Sourcing protoc"; same for
  `struct.Config`) are silent; prost's README (`https://raw.githubusercontent.com/tokio-rs/prost/master/README.md:60-67`)
  only says protoc has been required since prost-build 0.11 and is no longer bundled; the CHANGELOG
  has no protoc version entry. The claim "prost 0.13 requires protoc ≥ 3.15" appears in no prost
  source. The nearest hard evidence is CI: `PROTOC_VERSION: "3.25.3"` in
  `tokio-rs/prost/.github/workflows/ci.yml:14`, and upstream still passes
  `--experimental_allow_proto3_optional` in its own tests (`tests/build.rs:137`), a pre-3.15 idiom.
- **prost-build has no `buf` integration.** `grep -rniw buf` over the crate matches only local
  `String`/`Vec` variable names. Nothing in prost's docs recommends `buf generate`.
- The only protoc-free paths prost-build documents are `Config::compile_fds(FileDescriptorSet)` /
  `Config::load_fds` + `skip_protoc_run` + `file_descriptor_set_path` (`src/lib.rs:255-281`,
  `src/config.rs:560-599`), documented alongside **`protox`** ("a pure Rust implementation of
  `protoc`", crates.io `protox 0.10.0`, 2026-10-07). That is a real option if the toolchain must not
  depend on a system binary, at the cost of a second Rust parser.
- Vendoring options are third-party, not prost's own: **`protobuf-src`** (2.1.1+27.1, 2025-01-31),
  which prost's docs name (`src/lib.rs:126-133`, `std::env::set_var("PROTOC", protobuf_src::protoc())`)
  and which **compiles protoc from C++ source**, and **`protoc-bin-vendored`** (3.3.0, protoc 36.2;
  3.1.0 → protoc 28.2), which is *not* a dependency of prost-build in any version and which prost's
  docs never mention. Pairing them is DIY: `Config::protoc_executable(protoc_bin_vendored::protoc_bin_path()?)`.

### 1.3 build.rs + OUT_DIR vs committing generated Rust

| | `build.rs` → `OUT_DIR` | separate task + committed generated Rust |
| --- | --- | --- |
| Documented by upstream | Yes — the only pattern prost documents (`src/lib.rs:15-24`, `:47-70`; snazzy example repo) | No. prost's README, docs.rs and the crate contain **no guidance either way** (`grep -rni gitignore` in the crate → 0 hits) |
| protoc needed at build time | Yes (unless `protox`/`compile_fds`) | Yes, at generation time only |
| Where generated code lives | `target/debug/build/<pkg>-<hash>/out/review.v1.rs`, never in the tree | in the tree, so `cargo fmt`, `cargo clippy`, code-count tools and **any file-walking comment gate all see it** |
| `cargo fmt` reaches it? | No (verified: `include!`ed files are not followed) | Yes, unless the file is excluded — and see §4.2, exclusion options are nightly-only |
| `cargo clippy` reaches it? | **Yes** — `include!`d code is part of the crate and is linted | Yes |
| Reproducibility across machines | Depends on the protoc present at build time | protoc version is pinned only by whoever ran the generator |
| Cargo re-run hygiene | no `rerun-if-changed` emitted (`src/config.rs:1027-1030`); `write_file_if_changed` avoids churn | you must detect drift yourself |

prost emits one `.rs` per protobuf package into `out_dir` (`src/config.rs:840-866`), and prefixes
every module with the marker line `// This file is @generated by prost-build.`
(`src/config.rs:1146-1152`).

Note on maintenance: prost is flagged **passively maintained** (`README.md` badge; CHANGELOG entry
"Increase maintenance status to Passively Maintained (#1359)"), which states the maintainer expects
Google's own Rust protobuf (`github.com/protocolbuffers/protobuf/tree/main/rust`, crate
`google-protobuf`) to take over. Also: `prost-build` 0.13.5 pins `prost = "^0.13.5"` with
`default-features = false`, so your `Cargo.toml` must add `prost` with the `derive` feature for the
generated `#[derive(::prost::Message)]` to mean anything.

## 2. Browser side — ts-proto vs Protobuf-ES

Both are standard `protoc` plugins driven from the same `proto/*.proto`. Both were installed in
`/tmp/proto-scratch` and run against the same sample `review.proto` (10 messages + 1 enum + one
`oneof`, shaped like ADR-0006's payload: files, hunks, rows with `old_line`/`new_line`/`side`, both
whole file texts, comments).

| | **ts-proto 2.23.11** | **@bufbuild/protobuf 2.17.0 + @bufbuild/protoc-gen-es 2.17.0** |
| --- | --- | --- |
| Model | Standalone generated code: plain `interface` per message plus generated `encode`/`decode`/`fromJSON`/`toJSON`/`create`/`fromPartial` functions | Runtime library **plus** thin generated schemas: `_pb.ts` holds a base64 file descriptor and `GenMessage`/`GenEnum` handles; you call `create()`, `toBinary()`, `fromBinary()` from the library |
| Runtime import in generated code | `import { BinaryReader, BinaryWriter } from "@bufbuild/protobuf/wire"` | `import { … } from "@bufbuild/protobuf/codegenv2"` + `@bufbuild/protobuf` |
| Wire-format engine | `@bufbuild/protobuf/wire` (ts-proto 2.x migrated off `protobufjs`; README.markdown:10-20) | the whole Protobuf-ES runtime (its own README: "a complete implementation of Protocol Buffers in TypeScript … suitable for web browsers, Node.js, Deno, and Bun") |
| Bundle size for the sample payload (esbuild `--bundle --minify --format=esm`, entry that encodes+decodes one `Envelope`) | **23,521 B raw / 6,019 B gzip / 5,756 B brotli** (lean variant without JSON methods: 21,015 / 5,430 / 5,209) | **73,405 B raw / 19,945 B gzip / 18,777 B brotli**; the `@bufbuild/protobuf` runtime portion alone (create + fromBinary + toBinary, which pulls the reflect layer and `wkt/google/protobuf/descriptor_pb.js`) is 26,309 B raw / 8,382 B gzip |
| Generated file size | 31,154 B (76 B with `onlyTypes=true`) | 7,616 B `_pb.ts` (or 3,477 B `_pb.js` + 6,036 B `_pb.d.ts` with `target=js+dts`) |
| oneof shape | flat optional fields by default (`init?`, `context?`); discriminated union only with `--ts_proto_opt=oneof=unions` (`kind?: { $case: "init"; init: ReviewInit } \| …`) | discriminated union by default (`kind: { case: "init"; value: ReviewInit } \| … \| { case: undefined }`) |
| enum names | proto names verbatim (`SIDE_LEFT`), `UNRECOGNIZED = -1` added; `removeEnumPrefix` and `enumsAsLiterals` available | prefix stripped (`LEFT`), extra `UnknownEnum` member; `erasable_syntax=true` emits `as const` objects instead of `enum` |
| TypeScript | `target`-free: output is always TS. Requires a modern TS: with the TS 5.4.5 pulled transitively by `@bufbuild/protoplugin`, `@bufbuild/protobuf` 2.17.0's `.d.ts` files fail (`TS2315: Type 'Uint8Array' is not generic`); with **TS 5.7.3** or 7.0.2 and `target: es2024` (or es2022) everything typechecks | same engine constraint (it *is* `@bufbuild/protobuf`), plus documented environment options |
| Bundler | Needs module resolution for a bare specifier (`@bufbuild/protobuf/wire`): a bundler, or `importSuffix=.js` + import maps. README §ESM: pass `esModuleInterop=true` and `importSuffix=.js` for ESM execution | Needs the same. Official docs' Vite recipe: `out: src/gen`, `opt: target=ts, erasable_syntax=true` (`https://protobufes.com/reference/environments/`) |
| Extras you do not need here | service/client codegen is opt-in and irrelevant to a WebSocket (`outputClientImpl`, `outputServices`) — but 81 `--ts_proto_opt` switches exist, most of them RPC-shaped | reflection, registries, extensions, Connect RPC (separate package `@connectrpc/connect`), 100 % conformant against the official Protobuf test suite |
| Zero-dependency runtime? | no — must depend on `@bufbuild/protobuf` | `@bufbuild/protobuf` itself has **zero npm dependencies** (`package.json` `dependencies: None`), but it *is* the dependency |

Concretely: **the client-side dependency is roughly 3× larger with Protobuf-ES for this payload**
(~20 KB gzip vs ~6 KB gzip). The reason is structural, not incidental — `codegenv2` re-parses the
embedded `FileDescriptorProto` at runtime (`descriptor_pb.js` gets bundled), because Protobuf-ES
deliberately keeps reflection/registries alive. ts-proto's generated file *is* the wire format, so
only `BinaryReader`/`BinaryWriter` are pulled in.

Both need a bundler in practice. Under a `create-vite`-style tsconfig (`erasableSyntaxOnly: true`),
ts-proto's emitted `export enum` **fails** (`TS1294 … not allowed when 'erasableSyntaxOnly' is
enabled`), and so does Protobuf-ES's default `enum`; Protobuf-ES has `erasable_syntax=true`
(experimental) which passes, ts-proto has `enumsAsLiterals=true`. Verified for both.

Nothing in either project addresses WebSocket transport: for a raw WebSocket both reduce to "encode
to `Uint8Array`, hand it to `socket.send()`, decode the `ArrayBuffer` you get back". Protobuf-ES
documented helpers: `create`, `toBinary`, `fromBinary` (`https://protobufes.com/guides/messages/`);
ts-proto: `Message.encode(...).finish()` / `Message.decode(bytes)`.

## 3. Framing — one protobuf message per Binary frame

Defaults in `tungstenite` 0.28.0, `src/protocol/mod.rs:96-106`:

```
read_buffer_size: 128 * 1024
write_buffer_size: 128 * 1024
max_write_buffer_size: usize::MAX
max_message_size: Some(64 << 20)   // 67,108,864 B — documented as "incoming", mod.rs:78-81
max_frame_size:   Some(16 << 20)   // 16,777,216 B payload, header excluded — mod.rs:82-86
accept_unmasked_frames: false
```

`WebSocketConfig` is `#[non_exhaustive]` (`mod.rs:37-38`), so you must use the builder methods
(`WebSocketConfig::default().max_message_size(Some(n))`); a struct literal with `..Default::default()`
is a compile error (E0639) outside the crate. In 0.28.0 it is **not** re-exported at the crate root —
import `tungstenite::protocol::WebSocketConfig` (`src/lib.rs:38-46`). tungstenite 0.30.0 (latest) has
the identical defaults and identical call sites, so this analysis carries forward.

**Send side: no limit is enforced and no automatic fragmentation exists.**
`WebSocketContext::write` maps a message to exactly one frame with `fin = true`
(`src/protocol/mod.rs:505`: `Message::Binary(data) => Frame::message(data, OpCode::Data(OpData::Binary), true)`).
`max_frame_size` is referenced only in the read path (`mod.rs:615`), `max_message_size` only at
`mod.rs:686`, `:699`, `:707`. The only write-side check is the write-buffer limit
(`src/protocol/frame/mod.rs:253-255` → `Error::WriteBufferFull`). >64 KiB merely switches to the
64-bit length field (`frame/frame.rs:417-424`), it does not fragment. Note the documentation is wrong
here: `mod.rs:303` and `error.rs:48-50` both claim a write-side `Error::Capacity`, but
`CapacityError::MessageTooLong` is constructed only at read call sites
(`mod.rs:787`, `frame/mod.rs:182`, `message.rs:122`).

**Receive side: fragments are reassembled into one `Message`.** `read_message_frame`
(`mod.rs:611-711`) buffers `fin = false` payloads in an `IncompleteMessage`
(`protocol/message.rs:84-146`), concatenates `Continue` frames, and yields a single
`Message::Binary`. Limits: per-frame, checked eagerly at the header (`frame/mod.rs:177-186`), and
per-assembled-message (`mod.rs:784-791`, `message.rs:114-126`). Both raise the same variant:
`Error::Capacity(CapacityError::MessageTooLong { size, max_size })`, Display
`"Space limit exceeded: Message too long: {size} > {max_size}"`. tungstenite does **not** close the
connection or emit `CloseCode::Size` (1009) itself; the caller must handle it.

Measured against the vendored 0.28.0 (`/tmp/ws-scratch`, real TCP pair):

```
5 MiB  defaults      : send ok || server read ONE message, len=5242880
20 MiB defaults      : send ok -> server read ERROR: Capacity(MessageTooLong { size: 20971520, max_size: 16777216 })
                       then the writer sees Io(Os { code: 104, ConnectionReset })
20 MiB frame 32 MiB  : send ok || server read ONE message, len=20971520
2 MiB  msg max 1 MiB : send ok || server read ERROR: Capacity(MessageTooLong { size: 2097152, max_size: 1048576 })
```

So: **an oversized protobuf payload does not "get split" — it is sent whole in one giant frame and
kills the peer's read.** Nothing auto-fragments; manual fragmentation is available only via
`Message::Frame(Frame::message(data, OpCode::Data(Data::Binary), false))` followed by a `Continue`
frame (`protocol/message.rs:172-173`, `frame/frame.rs:293-301`), which is undocumented in tungstenite's
README.

The browser is not the weak link: RFC 6455 §5.4 says "A fragmented message is conceptually equivalent
to a single larger message whose payload is equal to the concatenation of the payloads of the
fragments in order", "A sender MAY create fragments of any size for non-control messages", and
"Clients and servers MUST support receiving both fragmented and unfragmented messages"
(<https://www.rfc-editor.org/rfc/rfc6455.txt>); the WHATWG API exposes whole messages only
(`message` event, `binaryType` `"blob"`/`"arraybuffer"`, default `"blob"`,
<https://websockets.spec.whatwg.org/>) — a Vue client never sees fragments. Neither RFC 6455 nor
WHATWG specifies a maximum message size; browsers impose undocumented ones.

**Through `axum` 0.8.9** (the likely server here): `axum::extract::ws::Message::Binary(Bytes)`, and
the upgrade carries the tungstenite config: `WebSocketUpgrade::max_message_size(usize)` and
`max_frame_size(usize)` (`axum-0.8.9/src/extract/ws.rs:193-203`, docs "defaults to 64 megabytes" /
"defaults to 16 megabytes"). axum's `WebSocket` is a `Sink`/`Stream` over messages, so `Message::Frame`
manual fragmentation is **not reachable** through axum's ws API. axum 0.8.9 pins
`tokio-tungstenite = "0.29.0"` (`axum-0.8.9/Cargo.toml:264`), not 0.28.

**Framing answer.** One protobuf message per WebSocket **Binary** frame. A length-prefixed envelope
would be redundant: RFC 6455 already delimits messages, tungstenite already reassembles fragments
into one `Message`, and the browser reassembles before the `message` event — a length prefix would add
a second, weaker framing layer and would not protect against the limit that actually bites
(`max_frame_size` on the *receiving* side). What *is* needed at the application layer:

- keep any single message well under the receiver's 16 MiB frame limit by splitting **at the payload
  boundary**, not at the frame boundary — i.e. one message per file (or per hunk page) rather than one
  message carrying two whole file texts. ADR-0006's context expansion is already per-file, so the
  natural shape is `ReviewInit` (structure only, no file texts) plus one `ContextExpansion` message
  per file on demand.
- check the encoded size in Rust **before** `send()`, because tungstenite's send path will happily
  queue a 70 MiB frame (verified) and only the peer fails.
- set `max_message_size`/`max_frame_size` explicitly rather than inheriting 64 MiB/16 MiB, and close
  the socket on `CapacityError::MessageTooLong` yourself.
- do not expect compression: tungstenite has **no permessage-deflate** ("There is no support for
  permessage-deflate at the moment", `tungstenite-0.28.0/README.md:75`; no compression feature in its
  `Cargo.toml`), and any frame with a non-zero reserved bit is rejected as
  `ProtocolError::NonZeroReservedBits` (`protocol/mod.rs:631-643`). Limits count uncompressed bytes.

## 4. Generated code against the "no comments at all" standard

### 4.1 What each generator actually emits (census of the same `review.proto`)

| Artifact | `//` lines | `///` lines | `/**` JSDoc openers | other |
| --- | --- | --- | --- | --- |
| prost-build, `.proto` **with** comments | 1 | **9** | 0 | — |
| prost-build, `.proto` **without** comments | 1 | **6** | 0 | — |
| prost-build, `disable_comments(["."])` on a commented `.proto` | 1 | **6** | 0 | — |
| prost-build, `skip_source_info()` | 1 | **6** | 0 | — |
| ts-proto default | 5 | 0 | 3 | `/* eslint-disable */` |
| ts-proto `comments=false,annotateFilesWithVersion=false` | **2** | 0 | **0** | `/* eslint-disable */` |
| ts-proto `onlyTypes=true` | 5 | 0 | 3 | `/* eslint-disable */` |
| protoc-gen-es `target=ts` | 2 | 0 | **52** (119 continuation lines) | `/* eslint-disable */`, `/*@__PURE__*/` annotations |

Details:

- **prost-build's comments are not all inherited from the `.proto`.** A comment-free `.proto` still
  yields 6 synthesized `///`: `/// Nested message and enum types in \`Envelope\`.` (the generated
  oneof module) and the `as_str_name` / `from_str_name` rustdoc blocks. `disable_comments`
  (`src/config.rs:395-413`) and `skip_source_info` (`src/config.rs:603-618`) remove only the
  proto-derived ones (9 → 6). Every module also starts with `// This file is @generated by prost-build.`
  (`src/config.rs:1146-1152`). Proto comments become `///` via protoc's `SourceCodeInfo`
  (`src/code_generator.rs:663-677`, `src/ast.rs:45-85`).
- **ts-proto's minimum is 2 `//` lines plus `/* eslint-disable */`.** The header block is hard-coded in
  `node_modules/ts-proto/build/src/options.js:389-397` (`// Code generated by protoc-gen-ts_proto. DO
  NOT EDIT.` + optional version lines + `// source: …`), and cannot be switched off;
  `annotateFilesWithVersion=false` drops the version lines, `comments=false` drops copied comments.
  Lint-hostile constructs in the default output: `any` in `fromJSON(object: any)`, `(reader as any)`
  casts for the decode recursion guard, `globalThis.Array<…>` in `DeepPartial`, and an extra
  `UNRECOGNIZED = -1` enum member.
- **protoc-gen-es is the most comment-dense** output: a JSDoc block on every message, field, oneof arm
  and enum value (`/** @generated from field: int32 old_line = 1; */`), `/*@__PURE__*/` annotations on
  every schema, and the header `// @generated by protoc-gen-es v2.17.0 with parameter "target=ts"` +
  `// @generated from file proto/review.proto …` (documented in its own docs:
  `https://protobufes.com/reference/generated-code/`). Its plugin options
  (`https://protobufes.com/reference/plugin-options/`: `target`, `import_extension`, `map_imports`,
  `json_types`, `erasable_syntax`) offer **no way to suppress comments**.
- Good news for a gate that only greps `//`/`///`: the TS generators' bodies are `/* … */` block
  comments, and both already emit `/* eslint-disable */`, so ESLint is silenced inside generated files
  by the generators themselves.

### 4.2 Mechanisms that actually work on this toolchain

- **`include!` from `OUT_DIR` keeps generated Rust out of every file-walking gate, and out of
  `cargo fmt`'s reach.** Verified: `cargo fmt` on a crate whose `pub mod proto { include!(…) }` points
  at a deliberately mis-formatted generated file left that file untouched. `cargo clippy`, however,
  **does** lint `include!`d code — verified: a `&Vec<i32>` parameter in an `include!`d file with the
  `@generated` header produced `error: writing \`&Vec\` instead of \`&[_]\`` under `-D warnings`.
  clippy has no `@generated` awareness and no per-file exclusion; the levers are `#[allow(…)]` /
  `#[expect(…)]` on the including module, or `[lints]` in `Cargo.toml` for the whole package. In
  practice prost's generated Rust was clippy-clean here (`cargo clippy --all-targets -- -D warnings`
  exit 0 on a crate including the generated `review.v1.rs`).
- **rustfmt's generated-file exclusions are nightly-only, so unavailable on this machine.** Setting
  `format_generated_files = false` or `ignore = ["gen/*"]` in `rustfmt.toml` with rustfmt 1.10.0
  prints `Warning: can't set …, unstable features are only available in nightly channel` and formats
  the file anyway (verified). rustfmt's own CHANGELOG confirms both are unstable: "rustfmt will now
  skip files that are annotated with `@generated` at the top of the file … if `format_generated_files`
  option is set to `false` (by default `@generated` files are formatted)" and
  "`generated_marker_line_search_limit` is a new unstable configuration option"
  (`https://raw.githubusercontent.com/rust-lang/rust/master/src/tools/rustfmt/CHANGELOG.md:307,630`).
  No rustup here means no nightly, so `@generated` markers are decorative for formatting purposes.
- **TypeScript side:** generated files sit in a directory of your choosing (`src/gen/` is the
  Protobuf-ES docs' own convention), which `.eslintignore`/flat-config `ignores`
  (`https://eslint.org/docs/latest/use/configure/configuration-files`), `.prettierignore`
  (`https://prettier.io/docs/ignore`) and tsconfig `exclude` (`https://www.typescriptlang.org/tsconfig/#exclude`)
  can all cover. `git ls-files` / a path-prefix rule in a comment gate is the reliable version, since
  ESLint is already disabled inside generated files by the generators.

## 5. Where the ticket's assumptions do not hold

1. **`PROTOC_BIN` does not exist.** prost-build reads `PROTOC` (and `PROTOC_INCLUDE`); `PROTOC_BIN` is
   another tool's convention. The ticket's `PROTOC_BIN`/`PROTOC` framing should be corrected to
   `PROTOC` / `Config::protoc_executable()`.
2. **No documented minimum protoc version exists in any prost source**, and no `buf` support exists in
   prost-build. The "docs say protoc is deprecated upstream in favour of `buf generate`" premise is
   unsupported by the protobuf project's own docs: `https://protobuf.dev/installation/` still documents
   installing `protoc` (pre-compiled binaries, package managers — "Ensure compiler version is 33.0+"),
   `protoc --version` on 36.1 emits no deprecation notice, and the protobuf release notes for
   36.x/37.x-rc deprecate language-specific `generic_service` options and Bazel proto fragments, not
   `protoc`. `buf` 1.75.0 is a fine driver for these plugins (ts-proto documents a `buf.gen.yaml`
   recipe, `strategy: all`), but as a runner, not as a replacement that prost-build or the protobuf
   project documents.
3. **The cached `tungstenite` 0.28.0 is not what this stack would build with.** `axum` 0.8.9 pins
   `tokio-tungstenite = "0.29.0"`; latest is 0.30.0. Defaults and call sites are identical across
   0.28-0.30, so the analysis holds, but reading 0.28.0 as "the" source is a slight mismatch.
4. ** tungstenite does not fragment large messages, and does not enforce its own message-size limit on
   send** — the ticket's "a payload that carries two whole file texts may exceed a frame" scenario does
   not degrade gracefully: the peer fails with `MessageTooLong` and resets. Also its docs claim
   write-side `Error::Capacity` behaviour the code does not implement.
5. **ts-proto no longer uses `protobufjs`.** ts-proto 2.x imports `@bufbuild/protobuf/wire`
   (`node_modules/ts-proto/README.markdown:10-20`); its own §Goals still says "Technically the
   `protobufjs/minimal` package is used for actually reading/writing bytes" — a stale statement in the
   package's README. Anyone cost-modelling this from `protobufjs` numbers is wrong.
6. **`prost` is passively maintained** (badge + CHANGELOG #1359), with the maintainer pointing at
   Google's own `google-protobuf` Rust crates (protobuf 36.2 release notes even record "the protobuf
   crate is superseded by google-protobuf"). Relevant to a long-lived tool, though nothing today
   replaces prost in practice.
7. **ADR-0006's amendment landed mid-research.** The copy this note was written against (`86ae44b`)
   still said "sends the frontend structured JSON"; `main` now carries the protobuf wording
   (`8d9f57c`, "ADR 0006: the frontend receives a protobuf payload", 2026-12-02), and this branch is
   rebased onto it. The ADR names protobuf but names no generator, no framing, and no size limit —
   which is the gap this note fills.

## 6. Recommendation (facts assembled into a choice)

- **Rust:** `prost-build` in `build.rs`, driven by a system `protoc` (36.1 is already installed and
  worked), generated Rust consumed via `include!(concat!(env!("OUT_DIR"), "/review.v1.rs"))`. Nothing
  generated is ever committed, so nothing generated can meet the comment gate; set
  `Config::disable_comments(["."])` if you want the `///` count minimal anyway, and pin the protoc
  you build with (`PROTOC` or `Config::protoc_executable`) so builds are honest about it. Use
  `protoc-bin-vendored`/`protobuf-src`/`protox` only if you decide the binary is a portability
  problem; none of that is prost's own recommendation except `protobuf-src`.
- **Browser:** `ts-proto 2.23.11` with `--ts_proto_opt=comments=false,annotateFilesWithVersion=false,oneof=unions,useOptionals=all,outputJsonMethods=false`,
  generated into a `gen/` directory, with `@bufbuild/protobuf` as the one runtime dependency
  (~5-6 KB gzip for this payload). If you would rather pay ~20 KB gzip for reflection, registries and
  buf-first tooling, Protobuf-ES 2.17.0 with `target=ts,erasable_syntax=true` is the coherent choice;
  both need a bundler, both need TypeScript ≥ 5.7 with ES2024 libs.
- **Framing:** one protobuf message per Binary frame, no length prefix, message per file so no message
  approaches the receiver's 16 MiB `max_frame_size`, with an explicit size check before `send()` and
  explicit `max_message_size`/`max_frame_size` on the axum upgrade.
- **Gate:** generated code lives in exactly two places that a gate can name — `target/**/build/*/out/`
  (invisible to file walking, visible to clippy) and `gen/` (visible to both). Excluding by path is the
  only mechanism that works on stable rustfmt; `@generated` markers are not honoured by rustfmt 1.10
  stable and are not honoured by clippy at all.

## 7. Reproduction

```bash
# Rust: prost-build 0.13.5 against system protoc 36.1, four comment variants
# /tmp/prost-scratch  (build.rs with Config::out_dir per variant: a-with-comments, b-no-comments,
#                     c-disable-comments, d-skip-source-info)
cargo build && grep -c '///' out/*/review.v1.rs

# WebSocket limits, tungstenite 0.28.0 vendored source, real TCP pair
# /tmp/ws-scratch: 5 MiB / 20 MiB / 20 MiB with max_frame_size(32 MiB) / 2 MiB with max_message_size(1 MiB)
cargo run --offline

# TypeScript: same proto through both generators, then esbuild bundle sizes
# /tmp/proto-scratch/proto/review.proto
protoc --plugin=$PWD/node_modules/.bin/protoc-gen-ts_proto --ts_proto_out=gen/tsproto proto/review.proto
protoc --plugin=$PWD/node_modules/.bin/protoc-gen-es --es_out=gen/es --es_opt=target=ts proto/review.proto
npx esbuild entry/tsproto.ts --bundle --minify --format=esm --target=es2022 --outfile=dist/tsproto.js
npx esbuild entry/es.ts      --bundle --minify --format=esm --target=es2022 --outfile=dist/es.js
npx tsc --noEmit --strict --target es2024 --module esnext --moduleResolution bundler entry/es.ts

# rustfmt: are @generated / ignore options available on stable?
printf 'format_generated_files = false\n' > rustfmt.toml && rustfmt --edition 2021 --check gen.rs

# clippy: does it lint include!d, @generated-headed code?
cargo clippy --all-targets -- -D warnings
```

## Sources

- prost-build 0.13.5 vendored source, `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/prost-build-0.13.5/`
  (`Cargo.toml`; `src/lib.rs:5-6,15-24,47-70,79,105-133,255-281`; `src/config.rs:395-413,560-599,603-618,633-642,721,745,816-866,921-957,1027-1030,1096-1152,1194,1231-1273`;
  `src/code_generator.rs:663-677,751-763`; `src/ast.rs:45-85`) — also at
  <https://docs.rs/prost-build/0.13.5/prost_build/> and <https://docs.rs/prost-build/latest/prost_build/>
- prost README + CHANGELOG, <https://raw.githubusercontent.com/tokio-rs/prost/master/README.md> (`:52` MSRV 1.85, `:60-67` protoc),
  <https://raw.githubusercontent.com/tokio-rs/prost/master/CHANGELOG.md> (0.14.6; "Passively Maintained (#1359)")
- crates.io API: `https://crates.io/api/v1/crates/{prost,prost-build,protox,protobuf-src,protoc-bin-vendored,tungstenite,tokio-tungstenite}`
  and `.../prost-build/0.14.6/dependencies`
- tungstenite 0.28.0 vendored source (`src/protocol/mod.rs:37-38,78-106,127-140,503-514,611-711,784-791`;
  `src/protocol/frame/mod.rs:161-194,253-255`; `src/protocol/frame/frame.rs:293-301,417-424`;
  `src/protocol/message.rs:84-146,172-173`; `src/error.rs:48-58,141-149`; `README.md:75`)
- axum 0.8.9 vendored source (`src/extract/ws.rs:159-210,772-797`, `Cargo.toml:264`)
- RFC 6455 §5.2, §5.4, §5.6, <https://www.rfc-editor.org/rfc/rfc6455.txt>; WHATWG The WebSocket API,
  <https://websockets.spec.whatwg.org/>
- ts-proto 2.23.11 installed package (`README.markdown:10-20,143-175,349-357,441,521,562,570,644`,
  `build/src/options.js:389-397`, `package.json`), <https://github.com/stephenh/ts-proto>
- @bufbuild/protobuf 2.17.0 + @bufbuild/protoc-gen-es 2.17.0 installed packages (`README.md`,
  `package.json` `exports`, zero `dependencies`), <https://protobufes.com/reference/generated-code/>,
  <https://protobufes.com/reference/environments/> (Vite recipe), <https://protobufes.com/reference/plugin-options/>,
  <https://protobufes.com/guides/messages/>
- protobuf.dev: <https://protobuf.dev/installation/>, <https://protobuf.dev/news/>; protobuf release
  notes via `https://api.github.com/repos/protocolbuffers/protobuf/releases` (36.1 installed, 36.2 latest stable,
  37.0-rc3)
- rustfmt: `rustfmt --version` 1.10.0 behaviour measured locally;
  <https://raw.githubusercontent.com/rust-lang/rust/master/src/tools/rustfmt/CHANGELOG.md:307,630>
- eslint / prettier / tsconfig exclusion docs: <https://eslint.org/docs/latest/use/configure/configuration-files>,
  <https://prettier.io/docs/ignore>, <https://www.typescriptlang.org/tsconfig/#exclude>
