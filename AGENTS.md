# rust-proxy Documentation Sites

This repository is the organization Pages repository `rust-proxy.github.io`, whose Pages site root is `https://rust-proxy.github.io/`. Each project is an independent static site under its own subpath. The root portal uses the first supported language in the browser’s preference list (Chinese or English), defaulting to Simplified Chinese.

- TUIC documentation: [rust-proxy.github.io/tuic](https://rust-proxy.github.io/tuic/).
- Config Studio (renders TUIC configuration by default): [rust-proxy.github.io/config-studio/](https://rust-proxy.github.io/config-studio/). It has its own HTML, CSS, WebAssembly, and theme, and runs standalone on any static server without depending on a documentation site or backend.
- Wind documentation: [rust-proxy.github.io/wind/zh](https://rust-proxy.github.io/wind/zh/) (Simplified Chinese) and [rust-proxy.github.io/wind/en](https://rust-proxy.github.io/wind/en/) (English), with a locale redirect page at [rust-proxy.github.io/wind](https://rust-proxy.github.io/wind/), built as mirrored bilingual Zensical sites with a header same-page language switcher, covering user guides, CLI/configuration reference, framework architecture, runtime state machines, Verus/Vest verification, and protocol/design specifications.

The sites are built with [Zensical](https://zensical.org/docs/); the configuration editor is built with **Rust WASM + Svelte 5**.

## Running Config Studio standalone

Requires Rust stable, the `wasm32-unknown-unknown` target, and Node.js 22.12+ (CI uses 24). Run all of the following commands from this repository's root:

```sh
rustup target add wasm32-unknown-unknown
npm ci --prefix config-studio
npm run dev --prefix config-studio
```

Open `http://127.0.0.1:8080/`. No Python or Zensical server is needed. Its application-schema selector currently provides independent TUIC server and client editors, covering multiple users, three certificate modes, SOCKS5 authentication, logging, connections, TCP/UDP forwarding, Quinn/quiche backends, outbound and ACL routing, DNS/GeoData, RESTful management, and HTTP/3 masquerading, plus a ClashRS editor covering inbounds, DNS, proxies, proxy groups, rules, providers, the external controller, TUN, and listeners. The page uses a responsive workbench: a keyboard-accessible section directory with active-section and error indicators, a searchable card-based editor form, and a sticky preview region that renders the live generated config with syntax highlighting, per-line XML explanations on hover or keyboard focus, validation, and copy/download. Medium screens use a compact section selector; narrow screens switch between editing and preview/export while retaining input and scroll positions. Search matches visible field labels, hints, and paths without indexing input values. Error links switch back to editing before focusing the field. Invalid inputs keep the preview available: flagged values are shown as `<placeholder>` alongside the validation warnings, while copy and download stay disabled until every field is valid. A header selector switches between the embedded Catppuccin flavors (Latte, Frappé, Macchiato, Mocha), driven by a registry in `ThemeStore` and semantic design tokens.

When [just](https://just.systems/) is installed, the repository root provides shortcuts:

```sh
just setup   # install locked dependencies for the first time
just dev     # compile WASM and start the editor
just dev-ui  # skip the WASM build when only changing Svelte/CSS
just wasm    # recompile Rust/XML while Vite is running
just check   # Rust, WASM, and Svelte checks
just browser        # build the editor, then run the Chromium/Firefox E2E suite
just browser-site   # build the assembled site, then test it at /config-studio/
just test-browser   # Svelte component tests in real browsers
```

Run `just` to see all build, preview, and browser-regression commands.

Standalone build:

```sh
npm run build --prefix config-studio
```

`npm run build` compiles the Rust library with the locked wasm-pack, runs the Svelte/TypeScript checks and the frontend unit tests, and then bundles the local JS/CSS/WASM with Vite. The first build downloads the wasm-bindgen tool matching the Cargo lock file. `npm run dev` compiles WASM first and then starts Vite; Svelte/CSS supports hot reloading. After changing Rust or XML, run `npm run wasm --prefix config-studio` in another terminal and refresh the browser.

The default build embeds every application schema listed in `config-studio/schema/schemas.txt`; the browser switches between them without fetching XML. `CONFIG_SCHEMA` still selects one XML for isolated reuse tests; paths are relative to `config-studio/` (or absolute). Alternative builds should output to a separate directory, and the environment and default WASM must be restored afterward; see the editor's DSL guide.

Artifacts live in `config-studio/dist/`. Hand the entire directory to a static server; it uses relative asset paths by default and supports either the root path or a subpath with a trailing `/`. The server must return `application/wasm` for `.wasm`; do not open the files over `file://`. For a fixed prefix, use `npm run build --prefix config-studio -- --base /your-prefix/`.

Credentials are generated with the browser Crypto API. All input, validation, and serialization happen locally in WASM; no third-party analytics scripts are loaded, inputs, themes, and credentials are not saved, and configuration is never submitted over the network. Copy and download include plaintext passwords, while the preview hides passwords by default.

Legacy `/config-editor/` links redirect to `/config-studio/`, preserving the query string and fragment. The page accepts a `schema` query parameter for direct links; it is an application-schema ID from `schema/schemas.txt` (currently `tuic-server`, `tuic-client`, or `clash-rs`). The selector keeps this parameter synchronized without discarding unrelated query parameters or the URL fragment. The legacy `mode` parameter is still read but no longer switches views. Unknown schemas safely fall back to the first registered schema.

## Running the documentation locally

Requires [uv](https://docs.astral.sh/uv/); `uvx` fetches the pinned Zensical and Python on demand, so no project virtual environment is created.

```sh
just docs
just docs-wind
```

Each documentation site has its own `zensical.toml` and `docs/`; the development server serves only one site at a time, and the configuration editor runs separately with the Vite server above. When adding a documentation site, create `<project>/zensical.toml` and `<project>/docs/`, and add it to the `build` recipe in `justfile` and to the portal links.

## Combined build and validation

```sh
# Rust core logic, DSL, configuration, and security boundaries
cargo test --workspace --locked
cargo +nightly fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --target wasm32-unknown-unknown --lib --locked -- -D warnings

# Check Svelte/TypeScript and run frontend unit tests after building WASM (build also runs this)
npm run check --prefix config-studio
npm run test --prefix config-studio

# Svelte component tests in real browsers (Chromium + Firefox; needs `npm run wasm` first)
npm run test:browser --prefix config-studio

# Build all documentation sites and the standalone editor into site/; no publishing
just build
cargo +nightly -Zscript tests/config-studio/check-site.rs

# Assemble a site preview (/, /tuic/, /wind/)
node tests/config-studio/serve.mjs --dir site --port 8765
```

Preview: `http://127.0.0.1:8765/`, `http://127.0.0.1:8765/tuic/`, `http://127.0.0.1:8765/config-studio/`, `http://127.0.0.1:8765/wind/`. Run `just setup` first to install the frontend dependencies; the combined build clean-builds each documentation site, places the standalone editor under `site/config-studio/`, and copies the prerendered Vite build from `portal/dist/` into `site/`. Stop the documentation development servers before a clean build to avoid cache conflicts.

### Standalone format parsing and real TUIC checks

```sh
# Generate test credentials and configuration dynamically; writes only to the ignored .cache/
cargo run --locked --example fixtures -- .cache/config-studio-fixtures

# Independent TOML/JSON/YAML parsers as a nightly cargo script
cargo +nightly -Zscript tests/config-studio/roundtrip.rs .cache/config-studio-fixtures/roundtrip.json

# Call the neighboring TUIC's real parsing functions and run a local SOCKS5 -> TUIC -> TCP echo
cargo +nightly -Zscript tests/config-studio/check-rust.rs --offline
```

The real parsing check requires the neighboring `../tuic`, its submodules, cached dependencies, and the corresponding build tools; omit `--offline` when the dependency cache is missing. The auxiliary Cargo project writes only to `.cache/`, starts from TUIC's lock file, and does not modify TUIC manifests, sources, lock files, or submodules. The loopback allowance applies only to the in-memory test configuration, and error diagnostics never print configuration contents.

### Browser checks

End-to-end tests use [Playwright Test](https://playwright.dev/) with Chromium and Firefox. A separate npm manifest and lock file keep the runner out of the application bundle, and each config launches the dependency-free Node server `tests/config-studio/serve.mjs` through Playwright's `webServer`. Run from the repository root:

```sh
npm ci --prefix tests/config-studio
npm exec --prefix tests/config-studio --no-install -- playwright install chromium firefox

# Standalone build served at the root (default Playwright config)
npm test --prefix tests/config-studio

# Assembled Pages build served at /config-studio/ (run `just build` first)
npm run test:site --prefix tests/config-studio

# XML reuse with schema/example.xml built into .cache/generic-site
CONFIG_SCHEMA=schema/example.xml npm run build --prefix config-studio -- --outDir .cache/generic-site
npm run test:generic --prefix tests/config-studio

# Interactive examples and their browser smoke tests
npm run storybook --prefix config-studio
# For the static build, generate the default WASM first.
npm run wasm --prefix config-studio
npm run build:storybook --prefix config-studio
npm run test:stories --prefix tests/config-studio

# Refresh visual baselines after reviewing diffs (Ubuntu 24.04, Chromium only)
npm run test:update --prefix tests/config-studio
```

Specs live in `tests/config-studio/e2e/`: `editor.spec.ts` (client and server schemas, TLS, routing, URL state, export, injection safety), `generic.spec.ts` (alternate XML description and Crypto-failure handling), and `visual.spec.ts` (Latte and Mocha page layouts, plus both pane states in all four themes). Chromium and Firefox projects run in parallel; traces, screenshots, and video are kept on failure and the HTML report is uploaded by CI. Visual baselines live under `e2e/__screenshots__/linux/` and are compared only with Linux Chromium so fonts stay deterministic; other platforms skip them. Coverage still includes WASM loading, user removal, input validation, forwarding edits, copy/download, escaping, mobile, theming, no external requests, and no input persistence.

## DSL and maintenance conventions

[Config DSL v6](config-studio/AGENTS.md) uses independent XML files to statically describe inputs, defaults, enums, conditions, lists, mappings, per-line output descriptions, and sensitive fields, deserialized with quick-xml + Serde; configuration descriptions are not written with Rust macros or closures. v6 adds root `locales`/`default-locale` attributes and a locale-partitioned `<strings>` pool whose entries are referenced with `@string/<name>` (missing locales fall back to the default, and `builtin.*` ids may be overridden). `schema/schemas.txt` registers the XML files embedded in the production selector, with one `locale:label` column per locale. The Rust session produces the form view, and Svelte renders it; generic projection and redaction live in `dsl.rs`, generic validation and field linkage in `dsl/rules.rs`, and basic address checks in `validation.rs`. TUIC branding, page sections, hints, cross-field rules, random-value generation declarations, and export commands are also entirely provided by XML. Frontend chrome text is compiled with Paraglide JS (inlang) under `config-studio/{project.inlang,messages}` into `ui/paraglide/` (ignored). Adding a target application requires a new XML file and one manifest entry; `schema/example.xml` provides a bilingual reuse example with no TUIC fields.

Configuration state is modified only by the Rust `Session`. Svelte submits generic field/collection operations and reads field display values, visibility, errors, and previews from `Snapshot`; per-line preview explanations are read from the declared output descriptions in Rust (`Snapshot.preview_lines`), so the frontend only highlights and displays them. It does not parse XML, evaluate conditions, or keep a second mutable copy of the configuration. JSON strings cross the WASM boundary, and both field display values and stable row identities are strings, avoiding JavaScript number precision loss. `ui/types.ts` corresponds to the display contract in `session/view.rs`; when changing the contract, update both sides and run the session tests plus both browser test suites. Copy and download obtain the original text through a separate `export` operation rather than reading the redacted preview.

| Path | Contents |
| --- | --- |
| `Cargo.toml` / `Cargo.lock` | Editor Rust workspace and locked dependencies |
| `tuic/zensical.toml` / `tuic/docs/` | TUIC Chinese documentation, navigation, field descriptions, and DSL documentation |
| `tuic/overrides/` | TUIC theme overrides and 404 page |
| `config-studio/` | Independently buildable Rust WASM + Svelte single-page application |
| `config-studio/ui/` | Layered frontend: `bridge/` (WASM/JSON boundary), `state/` (session, workbench, theme registry, viewport, URL), `lib/` (DOM and Prism helpers), `components/` (BEM + Svelte scoped styles), `styles/` (`theme.css` Catppuccin flavors and semantic tokens, `base.css`, `primitives.css`), and the `types.ts` display contract; unit tests use Vitest + jsdom |
| `config-studio/src/session.rs` / `session/view.rs` | Natively testable editing operations, form view, and preview export |
| `config-studio/src/wasm.rs` | WASM interface and browser Crypto API randomness adapter |
| `config-studio/package.json` / `vite.config.js` | Locked frontend tooling and static asset bundling |
| `config-studio/schema/schemas.txt` | Application-schema IDs, selector labels, and embedded XML sources |
| `config-studio/schema/tuic-server.xml` / `tuic-client.xml` | Independent TUIC server and client definitions |
| `config-studio/schema/clash-rs.xml` | ClashRS client configuration definition |
| `config-studio/src/dsl/xml.rs` / `dsl/wire.rs` / `dsl/parser.rs` | XML subset checks, Serde data model, and semantic validation |
| `config-studio/src/dsl.rs` | Data projection, type checking, and redaction |
| `config-studio/src/schema.rs` | Embedded XML, cached parse results, generic state, and stable row identities |
| `config-studio/src/dsl/metadata.rs` / `dsl/rules.rs` | Page metadata, random-value declarations, validation, and field linkage |
| `config-studio/schema/example.xml` | Complete application reuse example with no TUIC fields |
| `config-studio/src/model.rs` | Configuration generation entry point and three-format serialization |
| `config-studio/tests/` | XML DSL and configuration regression tests |
| `wind/index.html` | Static `/wind/` root entry page redirecting to `/wind/zh/` or `/wind/en/` based on browser locale |
| `wind/zensical.toml` / `wind/docs/zh/` | Wind Simplified Chinese documentation (`guide/`, `architecture/`, `protocols/`, `design/`), published under `/wind/zh/` |
| `wind/zensical.en.toml` / `wind/docs/en/` | Wind English mirror documentation (`guide/`, `architecture/`, `protocols/`, `design/`), published under `/wind/en/` and kept in sync with `docs/zh/` |
| `wind/overrides/partials/alternate.html` | Header language switcher override linking each page to its mirror URL across `/wind/zh/` and `/wind/en/` |
| `portal/` | Vite + Svelte portal with shadcn-svelte components. Run `npm run dev --prefix portal` for development and `just build-portal` for static HTML. |
| `justfile` | Build, check, and preview recipes; the `build` recipe assembles all documentation sites and the editor into `site/` without publishing |
| `tests/config-studio/` | Nightly cargo-script checks (`roundtrip.rs`, `check-rust.rs`, `check-site.rs`), the dependency-free `serve.mjs`, and the Playwright Test specs and configs under `e2e/` |
| `.github/workflows/deploy.yml` | GitHub Pages build and publish workflow |

TUIC documentation is maintained in Simplified Chinese. Wind documentation is maintained as mirrored bilingual Simplified Chinese (`wind/docs/zh/`, published at `/wind/zh/`) and English (`wind/docs/en/`, published at `/wind/en/`) trees with synchronized page paths, section numbering, and normative requirements, connected via the header language switcher and a root redirect page at `/wind/`. Because Zensical uses Python-Markdown with 4-space indentation, nested Markdown list items (and indented blocks inside list items) MUST use 4-space indentation per level; 2- or 3-space indentation is flattened into sibling items when rendered. After updating TUIC or Wind, verify the editor's version baseline and the actual runtime behavior of fields, and do not expose configuration that is not yet wired into client runtime logic as usable functionality. Examples use placeholder domains and test credentials generated at runtime, and do not include real deployment data.

## Publishing paths

The [CI and Pages workflow](.github/workflows/deploy.yml) runs on pull requests, pushes to `main`, and manual triggers:

- `check`: nightly rustfmt, stable native and WASM Clippy, Rust/XML DSL tests, and independent TOML/JSON/YAML parsing round trips through nightly cargo scripts. Zensical still runs on demand with `uvx`, with Python pinned to 3.13 via `UV_PYTHON`.
- `build`: builds the standalone SPA with wasm-pack, the Svelte checker, and Vite, assembles all documentation sites, checks site links and assets with the `check-site.rs` cargo script, and shares the site and default WASM package with the browser jobs.
- `browser`: independent Chromium and Firefox functional suites, Vitest components, Storybook examples, generic XML, axe-core accessibility scans and Linux visual comparisons. Use the failed suite’s Playwright artifact for review. Keep new baselines out of the deployment until reviewed.
- `deploy`: depends on `check`, `build` and all `browser` suites succeeding, and publishes only on pushes to `main` or manual runs; Pages write and OIDC permissions are granted only to this job, while pull requests only validate and build.

The published artifact is assembled in a temporary directory whose root is `https://rust-proxy.github.io/`: the portal page is at `/`, TUIC documentation at `/tuic/`, the standalone editor at `/config-studio/`, the Wind language redirect at `/wind/`, Wind Chinese documentation at `/wind/zh/`, and Wind English documentation at `/wind/en/`. No custom domain or `CNAME` is used, and the Pages source should be set to GitHub Actions. Real TUIC parsing and loopback tests still run in an environment with the neighboring repositories as described above.

The documentation has migrated from MkDocs to Zensical and no longer uses the i18n plugin. The old `/tuic/zh/` path does not generate a redirect; external links should be updated under `/tuic/`. A passing site build and configuration parse does not mean remote DNS, certificates, firewalls, or proxy connections have been verified.
