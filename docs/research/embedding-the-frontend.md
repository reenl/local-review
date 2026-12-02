# Embedding the frontend in the single binary

Research note for [reenl/local-review#4](https://github.com/reenl/local-review/issues/4), part of the
map in [#1](https://github.com/reenl/local-review/issues/1). Fetched and measured 2026-12-02 UTC.
The repo has no existing convention for research notes, so this lives at `docs/research/`.

## Answer

`rust-embed` 8.14.0, one derive, `#[folder = "frontend/dist/"]`. It is the only candidate with
releases in 2026 that does the whole job on stable Rust: it inlines every file in the folder with
plain `include_bytes!` in a release build and reads the same folder from disk in a debug build. It
needs no nightly feature, no build script, and no C toolchain — the embedded bytes land in `.rodata`
of the crate's own object files, which is a different sort of thing from the libgit2 link in
ADR-0003 and does not touch it.

The mechanism choice stops mattering once the bundler is configured properly. With Vite 8's
`base: "./"`, `build.sourcemap: false`, `build.cssCodeSplit: false` and
`build.rolldownOptions.output.codeSplitting: false` plus unhashed `entryFileNames` /
`chunkFileNames` / `assetFileNames`, the Vue client builds to **three files** (measured below:
`index.html` 0.25 kB, `assets/index.js` 157 kB, `assets/style.css` 0.02 kB). That is the "handful of
files" case, not the "hashed, chunked, sourcemap-sprinkled tree" case the ticket worried about, and
at ~160 kB even hand-rolled `include_bytes!` would work. Keep the output unhashed and single-chunk
and the embed crate is a convenience; leave it hashed and chunked and the extra complexity is
self-inflicted.

The dev loop is where the real decision is, and it is a decision about code paths, not about crates.
See §5.

## Method

Primary sources only, cross-checked against the source that owns each claim.

- Crate metadata, versions, features, yanks: `https://crates.io/api/v1/crates/<name>` and
  `.../<version>`.
- Crate **source**, read from the extracted registry copies at
  `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/<crate-version>/`, after `cargo add` in a
  scratch crate at `/tmp/scratch-embed` (nothing was added to this repo).
- Docs pages: `docs.rs` (rust-embed, include_dir), `doc.rust-lang.org` (`std::include_bytes!`),
  `vite.dev` (HTML and the `.md` mirrors), `rolldown.rs/reference/Interface.OutputOptions.md`.
- Measurements on this machine (rustc/cargo 1.99.1 Arch package, no rustup; libgit2 1.9.7;
  node 26.13.0, npm 11.20.0): build wall time and peak RSS via `os.wait4` rusage, binary sizes via
  `ls -l`, section sizes via `size -A`, linkage via `ldd`, dependency tracking via the emitted
  `target/**/examples/*.d` dep-info files, lint gate via `cargo clippy --all-targets -- -D warnings`.
- Frontend measurements: a real `vite build` in `/tmp/vite-probe2` with vite 8.4.1 (`npx vite@8`),
  default config and the embed-friendly config quoted in §6.

---

## 1. The candidates, as of 2026-12-02

| Crate | Latest | Published | MSRV | Maintenance evidence | Mechanism |
|---|---|---|---|---|---|
| `rust-embed` | **8.14.0** | 2026-11-11 | 1.80.0 (`Cargo.toml` `rust-version`) | releases 8.11.0 2026-01-14, 8.12.0 2026-07-08, 8.13.0 2026-10-07, 8.14.0 2026-11-11 (`changelog.md` shipped in the crate); 8.10.0 is **yanked**; crate self-declares `[badges.maintenance] status = "passively-maintained"`; repository `https://pyrossh.dev/repos/rust-embed` (crates.io `repository` field) | derive → per-file `include_bytes!` (release) or per-call FS read (debug) |
| `rust-embed-for-web` | 11.5.0 | 2026-11-18 | – | active fork, `github.com/SeriousBug/rust-embed-for-web`; default features `interpolate-folder-path`, `include-exclude` | same, but stores files **both compressed and uncompressed** on purpose: "Contents of the file may be stored multiple times, both compressed and uncompressed" (its README) |
| `include_dir` + `include_dir_macros` | 0.7.4 | **2024-06-17** | 1.64 | GitHub `Michael-F-Bryan/include_dir`: last push **2024-07-05**, 37 open issues → dormant | macro → per-file `include_bytes!`, always, in every profile |
| `include-flate` | 0.3.5 | 2026-10-27 | – | active | the compressor behind rust-embed's `compression` feature |
| `static-serve` | 0.6.4 | 2026-09-06 | – | active | Axum-only `embed_assets!` macro (gzip/zstd, ETag, range requests) — a serving layer, not a general substrate |
| `embed-file` | 0.2.0 | 2024-11-09 | – | dormant | single-file "rust-embed for files" |
| `std::include_bytes!` / `include_str!` | Rust 1.38.0 | – | any | language | one file per macro call |

Nothing "newer" is credible. The actively-released options in 2026 are rust-embed and its
`-for-web` fork; `include_dir` has not had a release since 2024-06-17, and its repository was last
pushed 2024-07-05.

**Feature flags are opt-in.** docs.rs reports for rust-embed 8.14.0: "This version has 21 feature
flags, 0 of them enabled by default." (`compression`, `debug-embed`, `deterministic-timestamps`,
`include-exclude`, `interpolate-folder-path`, `mime-guess` are all off unless you ask;
`#[include = ...]` / `#[exclude = ...]` are hard errors without `include-exclude` —
`rust-embed-impl-8.14.0/src/lib.rs`.)

**Stable-only is fine.** Both crates compile on 1.99.1 here. `include_dir_macros-0.7.4/src/lib.rs`
carries `#![cfg_attr(feature = "nightly", feature(track_path, proc_macro_tracked_env))]` — the only
nightly gate in either crate, and it only buys incremental-compile caching. It is unusable on this
machine: a proc-macro crate using `#![feature(track_path)]` fails with `error[E0554]: '#![feature]'
may not be used on the stable release channel` and `cannot find 'tracked_path' in 'proc_macro'`
(measured, `/tmp/trackcheck`).

## 2. How the embedding actually happens (source, not docs prose)

`rust-embed-impl-8.14.0/src/lib.rs`, `embed_file()`, emits per file:

```text
const BYTES: &'static [u8] = include_bytes!(#full_canonical_path);
```

with `full_canonical_path` an absolute path produced in `impl_rust_embed()` by joining a relative
`#[folder]` onto `CARGO_MANIFEST_DIR`. The files are collected by `rust_embed_utils::get_files`
(`walkdir`, `sort_by_file_name`) and assembled into one `impl` containing:

```text
static ENTRIES: &'static [(&'static str, #entry_type)] = &[ #(#match_values)* ];
let position = ENTRIES.binary_search_by_key(&key.as_str(), |entry| entry.0);
```

so lookup is a binary search over a sorted static table, plus `const ITEMS: [&str; N]` for `iter()`.
With the `compression` feature the same slot holds `flate!(static BYTES: IFlate from …)` (include-flate).

`include_dir_macros-0.7.4/src/lib.rs` does the same per-file `include_bytes!(#abs)`, but nests it in
`Dir::new(path, &[DirEntry::File(File::new(name, bytes))…])` trees. Lookup is a **recursive linear
scan** (`include_dir-0.7.4/src/dir.rs::get_entry`), not a search. Its own crate docs still say the
files are "essentially embedded as Rust byte strings" and quote a data point ("Using
`include_dir!("target/")` increased the compile time to 5 seconds and used 730MB of RAM, generating a
72MB binary") — that description predates the `include_bytes!` implementation it now emits.

`std::include_bytes!` (doc.rust-lang.org): "Includes a file as a reference to a byte array. The file
is located relative to the current file… This macro will yield an expression of type `&'static [u8; N]`".

### Handful of files vs. a chunked, hashed, sourcemap-emitting tree

Measured with a synthetic dist-like folder (`/tmp/scratch-embed/assets`, 1,637,060 B total:
469,780 B JS, 266,890 B CSS, 900,046 B `.js.map`, `index.html`, `favicon.svg`):

| What | Number |
|---|---|
| release binary, no assets (`fn main`) | 444,648 B |
| release binary, all 5 files embedded | 2,091,416 B — `.rodata` 1,658,004 B, i.e. assets ≈ 1:1 |
| same **without** the 900 kB sourcemap | 1,191,032 B |
| release binary + `compression` feature | 1,519,360 B — `.rodata` 1,658,004 → 604,652 B, **`.text` 245,608 → 656,072 B** (a zstd/flate decoder is linked in and `Asset::get()` decodes per call; `Asset::compressed()` + `Metadata::content_encoding()` serve them pre-compressed) |
| stress: 40 × 1 MiB files, rust-embed release | +1.34 s, 438 MiB peak RSS, binary 42,397,376 B |
| stress: same 40 × 1 MiB, include_dir release | +0.58 s, 422 MiB peak, binary 42,391,656 B |

So cost is linear in total bytes for both crates; the extra ~0.7 s in rust-embed is its derive
reading and **SHA-256 hashing every file at macro expansion in every profile**
(`rust-embed-impl-8.14.0/src/lib.rs::embed_file` → `rust_embed_utils::read_file_from_fs`). That cost
is paid even in a debug build, where the bytes are not embedded: 1.10 s, 210 MiB peak for the 40 MB
folder.

A sourcemap is embedded like any other file unless excluded. `#[exclude = "*.map"]` works once
`include-exclude` is enabled (measured: the nested `assets/index-Bq7Zx1.js.map` was dropped; note
globset's `*` crosses `/`, since `PathMatcher` builds plain `globset::Glob`s over the relative path).
Cheaper still: don't emit sourcemaps at all (§6).

## 3. Interaction with ADR-0003 (portability)

ADR-0003: "libgit2 links against a system copy where one is available, and is vendored for
portability." What that means at build time, from `libgit2-sys-0.18.8+1.9.7/build.rs`:
`try_system_libgit2()` probes `pkg-config` for `libgit2` (and `libgit2-experimental`);
`vendored` or `zlib-ng-compat` skip the probe and compile the bundled libgit2 submodule with `cc`
into `$OUT_DIR/build/libgit2.a`, emitting `cargo:rustc-cfg=libgit2_vendored` and
`rerun-if-changed=libgit2/include|src|deps`; `LIBGIT2_NO_VENDOR` forces the system copy and aborts if
none is found. `git2` 0.21.0 has `default = []`, with `vendored-libgit2 = ["libgit2-sys/vendored"]`.

Measured on this machine:

| Build | Binary | Linkage | Cost |
|---|---|---|---|
| `git2 = "0.21"` (defaults) | 507,776 B | dynamic: `libgit2.so.1.9 => /usr/lib/libgit2.so.1.9`, `libssl`, `libssh2`, `libz`, `libzstd` | baseline |
| `git2/vendored-libgit2` | 1,435,784 B | no dynamic libgit2/ssl/ssh2; static `$OUT_DIR/build/libgit2.a` | +9.3 s wall, 402 MiB peak, needs a C compiler |

**Embedded assets do not enter that picture at all.** `include_bytes!` produces a `&'static [u8]`
const in the crate's own object file: no build script, no `pkg-config`, no `cc`, no
`cargo:rustc-link-lib`, no linker input. Measured: `.rodata` grew 19,908 → 1,658,004 B with assets;
`ldd` of an asset-embedding binary shows nothing new. The vendored fallback behaves identically
whether or not assets are embedded.

What embedding **does** change about the build — and these are the things to design against:

1. **The frontend build becomes a hard prerequisite of the Rust build.** The derive fails when the
   folder is missing, in debug too:
   `error: #[derive(RustEmbed)] folder '/tmp/scratch-embed/frontend/dist/' does not exist. cwd: '/tmp/scratch-embed'`
   (measured). `#[allow_missing = true]` produces an empty embed instead (measured: `files=0`).
   The map's destination says `mise run check` is green on a clean clone — so either the check gate
   builds the frontend before cargo, or the derive carries `#[allow_missing = true]`.
2. **Compile time and peak RSS become functions of asset bytes** (numbers above). A localhost UI
   bundle is nothing; a `dist/` that accidentally contains `node_modules`-shaped junk is visible.
3. **Debug binaries are tied to the build machine.** A relative `#[folder]` is baked as an absolute
   path under `CARGO_MANIFEST_DIR` (`rust-embed-impl-8.14.0/src/lib.rs`), so a debug binary reads
   *that* directory at runtime — verified by running a debug binary from `/tmp/elsewhere`: it served
   the manifest-dir files while its cwd contained nothing. Release binaries carry the bytes and are
   location-free — verified by moving the assets folder out of the way and running the release binary
   successfully.
4. **Reproducibility.** The derive embeds a SHA-256 per file plus `last_modified`/`created`
   (`rust-embed-utils-8.14.0/src/lib.rs`), which makes the binary non-reproducible unless the
   `deterministic-timestamps` feature zeroes them; `SOURCE_DATE_EPOCH` is honoured by
   `read_file_from_fs` (same file, lines 152-155).
5. **The `compression` feature is the one asset option with a real portability cost.** `cargo tree`
   shows `rust-embed/compression` → `include-flate` → `zstd`/`zstd-sys` **and** `libz-sys`, both
   `cc`-built. That is the same *kind* of build step as vendoring libgit2, bought for a size win
   (§2 table) that a 160 kB bundle does not need. Without `compression`, rust-embed's whole tree is
   pure Rust: `syn`, `quote`, `proc-macro2`, `walkdir`, `sha2`, `globset`, `mime_guess`.
   `include_dir`'s tree is only `proc-macro2` + `quote`.
6. **The gate is unaffected.** `cargo clippy --all-targets -- -D warnings` passes cleanly against
   rust-embed and include_dir usage in both debug and release profiles (measured). Related to the
   map's "where does generated code live" question: rust-embed's derive emits `///` doc comments in
   the impls it generates, but that code never exists as a file, so `rustfmt` and any file-scanning
   comment check cannot see it — unlike protoc/prost-generated Rust, which lands on disk and does
   need an exemption boundary.

## 4. Compile-time freshness: what cargo actually notices

`include_bytes!` inputs **are** recorded in the dep-info (`.d`) files rustc emits, but only for the
profile that actually expanded the macro. Measured, same crate, same folder:

| Profile / mechanism | assets listed in `target/**/embed.d` | cargo rebuilds when an asset's **content** changes |
|---|---|---|
| rust-embed, debug, no `debug-embed` | **no** | **no** — "Finished in 0.02s", binary mtime unchanged, new bytes served anyway (read from disk) |
| rust-embed, release | yes | yes (0.22 s) |
| rust-embed, debug + `debug-embed` | yes | yes (0.18 s) |
| include_dir (any profile) | yes | yes (0.09 s) |
| hand-rolled `include_bytes!` (any profile) | yes | yes (0.08 s) |

One trap worth knowing, because it is invisible until it bites: a **new** file appearing in the
folder does **not** force a rebuild in a release build — cargo said "Finished in 0.02s" after
`assets/extra-NEW.js` was added, and the rebuilt-then-run binary still embedded 5 files, not 6. A
**modified or deleted** embedded file does force one (verified by renaming an embedded file, which is
exactly what a hashed Vite build does: old names disappear, so the stale dep-info entry forces the
derive to re-run). Consequence: with **unhashed, fixed filenames** the file set is stable and the
case cannot arise; `build.emptyOutDir` (default `true` when `outDir` is inside `root`, vite.dev
build-options) guarantees old files are removed each build.

## 5. The dev loop, and the second code path

rust-embed's documented contract (crate docs, `rust_embed::RustEmbed`): "If the feature
`debug-embed` is enabled or the binary was compiled in release mode, the file information is embedded
in the binary… Otherwise, the information is read from the file system on each call."

Mechanically that is two generated implementations of the same trait for the same type:
`#[cfg(not(debug_assertions))] impl Asset` (+ `impl RustEmbed`) and `#[cfg(debug_assertions)] impl
Asset` (+ `impl RustEmbed`), with `debug-embed` replacing both by returning the embedded impl alone
(`generate_assets()`: `if cfg!(feature = "debug-embed") { return embedded_impl; }`). The split leaks
into the public API too: `Filenames` has cfg-dependent variants, documented as "Do not try and match
on it, as different variants will exist depending on the compilation context."

Bluntly: **yes, it is a second code path.** The call site is single (`Asset::get(path)`,
`Asset::iter()`), so nothing in the Review server branches, but the crate contains two
implementations and the difference is observable — `Cow::Owned` vs `Cow::Borrowed`, a filesystem read
that can fail, a debug binary that only works where it was built, a folder that must exist at compile
time anyway (the derive still walks and hashes it).

The options, all documented:

- **rust-embed default** — debug reads from disk. Zero config, no Rust recompile on a Vue edit
  (measured: cargo "Finished in 0.02s", new HTML served from the same binary). Two impls inside the
  dependency.
- **`debug-embed`** — one impl, always embedded; the dev loop then depends on the *bundler*, not on
  Rust: a Vue edit costs a `vite build` plus a ~0.18 s Rust recompile for a 1.6 MB asset set (0.09 s
  for include_dir).
- **include_dir or hand-rolled `include_bytes!`** — one code path by construction, always embedded,
  always recompiles.
- **No Rust-side embedding in dev at all**: run the Vite dev server and point the browser at it (or
  proxy it), with Rust embedding always. `server.proxy` is documented as dev-only ("Configure custom
  proxy rules for the dev server… If a request matches any of the configured proxy rules, the request
  won't be transformed by Vite"), and the map already lists this dev-loop shape as unresolved. Its
  documented WebSocket caveat matters here because comms are a WebSocket: "Vite does not check the
  origin of WebSocket requests before proxying. The proxy target is expected to check the `Origin`
  header."

Given a 3-file, ~160 kB output, the honest reading is that "editing Vue must not force a Rust
recompile" buys ~0.1-0.2 s per edit and costs a permanent dual implementation in the dependency. If
the standard is "no abstraction used once" and a debug/release split is unwelcome, `debug-embed` (or
`include_dir`) with the Vite dev server for the fast loop is the shape that keeps one code path. If
the fast loop matters more than symmetry, rust-embed's default is documented, maintained behaviour
rather than a bespoke hack.

## 6. Vite options that keep the output small and predictable

Verified version: **vite 8.4.1** (npm `latest`, published 2026-12-02; `v8.0.0` was released
2026-03-12). Vite 8 bundles with **Rolldown** (`vite` 8.4.1 depends on `rolldown ~1.3.4`;
vite.dev llms.txt: "a build command that bundles your code with Rolldown"), minifies with Oxc, and
minifies CSS with Lightning CSS.

Names and defaults quoted from `https://vite.dev/config/build-options` and
`https://vite.dev/config/shared-options`:

- `base` — default `/`. Valid values include "Empty string or `./` (**for embedded deployment**)".
  Guide (`/guide/build#relative-base`): "If you don't know the base path in advance, you may set a
  relative base path with `"base": "./"` or `"base": ""`. This will make all generated URLs to be
  relative to each file." Also a CLI flag: `--base <path>`.
- `build.sourcemap` — `boolean | 'inline' | 'hidden'`, **default `false`**. CLI `--sourcemap` default
  `false`. The default build emits no `.map` (verified in a real build).
- `build.outDir` `dist`; `build.assetsDir` `assets`; `build.copyPublicDir` `true`;
  `build.emptyOutDir` `true` if `outDir` is inside `root`; `build.assetsInlineLimit` `4096` (0
  disables base64 inlining); `build.reportCompressedSize` `true`;
  `build.chunkSizeWarningLimit` `500`; `build.watch` `null`; `build.chunkImportMap` `false`
  (experimental).
- `build.cssCodeSplit` — **default `true`**; "If disabled, all CSS in the entire project will be
  extracted into a single CSS file."
- `build.modulePreload` — default `{ polyfill: true }`; "By default, a module preload polyfill is
  automatically injected… The polyfill can be disabled using `{ polyfill: false }`."
  `build.polyfillModulePreload` is deprecated in favour of it.
- `build.minify` — `boolean | 'oxc' | 'terser' | 'esbuild'`, **default `'oxc'` for client builds**;
  `'esbuild'` is documented as deprecated.
- `build.target` — default `'baseline-widely-available'`.
- `build.manifest` — default `false`: "a mapping of non-hashed asset filenames to their hashed
  versions, which can then be used by a server framework to render the correct asset links". This is
  the escape hatch **if** hashing is kept; it is not needed if hashing is off.
- `build.rollupOptions` — **deprecated**: "This option is an alias of `build.rolldownOptions` option.
  Use `build.rolldownOptions` option instead." Type `RolldownOptions`. Anything chunk- or
  name-shaped now belongs to Rolldown's `OutputOptions`.
- There is **no documented "turn off hashing" switch.** Vite sets the Rolldown name patterns
  internally (`assets/[name]-[hash].js`, `assets/[name]-[hash][extname]` — present verbatim in
  `node_modules/vite/dist/node/chunks/*.js`). You turn hashing off by overriding the patterns.

From `https://rolldown.rs/reference/Interface.OutputOptions`:

- `output.codeSplitting` — `boolean | CodeSplittingOptions`; `true` "Default behavior, automatic code
  splitting. **(default)**"; `false` "Inline all dynamic imports into a single bundle (equivalent to
  deprecated `inlineDynamicImports: true`)".
- `output.inlineDynamicImports` — struck through in the Rolldown docs, deprecated. Vite 8.4.1 warns:
  "`inlineDynamicImports option is deprecated, please use codeSplitting: false instead.`" (measured).
- `output.entryFileNames` / `output.chunkFileNames` / `output.assetFileNames` — string patterns with
  `[name]`, `[hash]`, `[extname]` placeholders; `assetFileNames` default `'assets/[name]-[hash][extname]'`.
  Dropping `[hash]` from the pattern is the documented way to get fixed names.
- `output.manualChunks` — struck through/deprecated, "Provided for Rollup compatibility", and "If
  `manualChunks` and `codeSplitting` are both specified, `manualChunks` option will be ignored."

Measured output for the same tiny Vue-shaped app (`/tmp/vite-probe2`, vite 8.4.1):

- Default config: 4 files — `index.html`, `assets/index-DVt_XQfe.js`, `assets/big-GeswYKQj.js`
  (dynamic-import chunk), `assets/index-CC2oWxqp.css`; `index.html` references
  `/assets/…` absolute paths; a modulepreload polyfill IIFE is inlined at the top of the entry chunk.
- Embed config:

  ```js
  export default {
    base: './',
    build: {
      outDir: 'dist',
      sourcemap: false,
      cssCodeSplit: false,
      modulePreload: { polyfill: false },
      rolldownOptions: {
        output: {
          codeSplitting: false,
          entryFileNames: 'assets/[name].js',
          chunkFileNames: 'assets/[name].js',
          assetFileNames: 'assets/[name][extname]',
        },
      },
    },
  }
  ```

  → 3 files: `index.html` 0.25 kB, `assets/index.js` 157.06 kB (gzip 29.31 kB), `assets/style.css`
  0.02 kB; `index.html` references `./assets/index.js` and `./assets/style.css`. Build time 37 ms.

## 7. What this means for the ticket

1. Use `rust-embed = { version = "8.14.0", features = ["mime-guess", "include-exclude"] }` with
   `#[derive(Embed)] #[folder = "frontend/dist/"] #[exclude = "**/*.map"]`, and serve the SPA with an
   axum `fallback` handler — the crate ships exactly that example
   (`rust-embed-8.14.0/examples/axum-spa/main.rs`: `Router::new().fallback(static_handler)`, index.html
   returned for paths without a dot). `mime-guess` is what makes `Content-Type` available; without it
   `EmbeddedFile::metadata` has no mimetype.
2. Do not turn on `compression` for this app: it costs `zstd-sys`/`libz-sys` C builds (against
   ADR-0003's dependency-light preference), links a decompressor into `.text`, and decodes on every
   `get()` — for a 160 kB localhost bundle.
3. Decide the dev loop as a code-path question, not a crate question: `debug-embed` (or
   include_dir/hand-rolled) for one path plus a Vite dev server, or rust-embed's default for no Rust
   recompile at the price of a documented dual implementation. Both are supported by the crate's own
   documentation; neither needs a nightly feature.
4. Make `mise run check` build the frontend before cargo, or carry `#[allow_missing = true]`, or a
   clean clone will not compile at all.
5. Configure Vite as above so the embedded folder is three stable files: that keeps the embed simple,
   keeps the cargo freshness rules honest (§4), and means the frontend needs no knowledge of hashed
   names — which matters because the Rust side owns every coordinate the client renders (ADR-0006).

### Where the ticket's assumptions did not survive contact with the sources

- "or something newer" — there is nothing newer worth using. `include_dir` 0.7.4 has been unreleased
  for two and a half years and its repo has 37 open issues; rust-embed 8.14.0 shipped 2026-11-11 (and still calls itself
  "passively-maintained" in its own `Cargo.toml`).
- "a proc-macro the standards would object to" — every folder-level mechanism here *is* a proc
  macro; there is no non-proc-macro way to walk a directory at compile time on stable Rust. The
  nightly-only part (`track_path`) is unavailable here and is only a caching nicety.
- "a hashed, chunked, sourcemap-sprinkled tree (needs a real embed crate)" — that output is a
  default, not a law: sourcemaps are off by default already, hashing comes from name patterns you
  override, and chunk splitting is off with `output.codeSplitting: false`.
- The ADR-0003 worry is misplaced as stated: embedded assets are `.rodata` in the crate's own objects
  and never touch the link step or the vendored-libgit2 fallback. The real build-ordering costs are
  the mandatory `dist/` folder and the optional `compression` feature's C builds.
- rust-embed's README says debug resolves the folder "relative to where the binary is run from".
  In 8.14.0 it does not: relative folders are resolved against `CARGO_MANIFEST_DIR` at macro
  expansion and canonicalized at runtime (source; 8.12.0→8.14.0 changelog entries; measured). Debug
  binaries are tied to the machine that built them.
- The ticket's framing implies Vite is a Rollup wrapper. In vite 8.4.1 it is Rolldown, and
  `build.rollupOptions` plus `output.inlineDynamicImports` / `manualChunks` are deprecated in the
  project's own docs.
