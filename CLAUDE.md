# Sito – Project Context

> "Sito" is Polish for *sieve*: the app sifts through photo series and keeps the best shot.

Desktop app that finds **series of similar shots** in a large photo gallery and suggests the best photo of each series. Domain knowledge is in [docs/domain/](docs/domain/README.md) (see [Where knowledge lives](#where-knowledge-lives)).

Platforms: developed on Windows, macOS later.

## Language

- **UI languages: Polish (the app's own), English and German** (see [docs/domain/languages.md](docs/domain/languages.md)). Every user-facing string exists in all three: `ui/src/i18n/pl.json`, `en.json`, `de.json` (a test checks keys, plural forms and placeholders), and the native menu's labels in `src-tauri/src/menu/labels.rs`. German texts written by Claude are reviewed by the user before a release. Unit tests and the mocked e2e tests run in Polish.
- **Everything else is English:** code, identifiers, comments, commit messages, PR descriptions, docs and this file.
- Never hardcode UI strings in components. Keep them in the translation files via i18next.
- **Polish plurals have three forms** (1 zdjęcie, 2 zdjęcia, 5 zdjęć). Always use proper plural rules (ICU / `Intl.PluralRules`), never `count === 1 ? a : b`.
- Format dates and numbers with the current locale, through `ui/src/i18n/formats.ts` (`useFormats`), never a fixed locale.
- Each language uses its own quotation marks („…” Polish, “…” English, „…“ German).
- Use correct Polish diacritics (ą, ć, ę, ł, ń, ó, ś, ź, ż) in UI text and make sure the chosen font renders them.

## Hard rules

- **Never delete files.** Rejected photos are only moved to a quarantine folder or the system trash. Every action is logged in SQLite so it can be undone.
- Everything runs **locally and offline**. No photos, embeddings or face data leave the machine.
- The app **only suggests**. The user always makes the final decision.
- `crates/core` has **no dependency on Tauri or UI code**.
- Small, focused changes. New logic in `core` comes with tests.

## Development workflow

- **GitHub repo:** https://github.com/lukaszkalnik/sito (branch `main`).
- **Unit tests:** every new piece of logic gets unit tests (Rust: `#[cfg(test)]` modules / `tests/`; frontend: Vitest + Testing Library). Bug fixes come with a regression test.
- **Linters and static checks** must pass before every commit:
  - Rust: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (clippy pedantic is enabled workspace-wide)
  - Frontend: oxlint (`--deny-warnings`), Prettier, `tsc -b`
- **Commit and push every self-contained change, directly on `main`.** Development is trunk-based: no feature branches or pull requests for the work itself; always commit on `main` and push to `main`. A short-lived helper branch is fine where one is needed and never carries work meant to stay (e.g. pushing a deliberately reintroduced bug to run a workflow by hand and show that a test catches it; delete the branch afterwards). Dependabot's monthly pull request updating the pinned workflow actions is the one pull request, which the user reviews and merges on GitHub (see `docs/RELEASING.md`, Pinned actions). One logical change per commit, Conventional Commits style (`feat:`, `fix:`, `refactor:`, `test:`, `docs:`, `chore:`, `ci:`), with tests and checks green. Push right after committing.
- **Pause at process milestones so the context can be cleared.** At each point below, stop before starting the next piece of work and offer the user the chance to clear the context:
  - a plan is written into its slice file and approved by the user (before implementing it);
  - testing of a slice is finished. Do not pause when a slice becomes ready for testing (status 🧪): start the debug build and let the user test it in the same session, which keeps the context for fixes from testing. A slice may stay 🧪 for a long time when the user cannot test it yet (e.g. it needs a release or another machine); that does not block other slices, and the next prompt need not mention it;
  - a release is published and installed. Releases are made only when the user asks for one, not after every slice; between them the user tests debug builds.

  Before pausing, make sure the slice files and the roadmap record where things stand (status, what is done, what comes next), so a fresh session can continue from them alone. Then write the next prompt for the fresh session (self-contained, pointing at the slice file), copy it to the clipboard (`LC_CTYPE=UTF-8 pbcopy` on macOS, since the shell may run with the C locale and `pbcopy` would then mangle non-ASCII characters; `Set-Clipboard` on Windows) and show it in the closing message. Only once the prompt is in the clipboard, offer a plain clear-context button (it clears at once, so never one that also posts instructions the user would need to read first); the user then pastes the prompt into the fresh session.
- **Test every feature yourself in the real app before handing it over.** After implementing a feature or a fix, drive the app on the local machine with computer use and go through its cases (see [Testing](#testing)) before telling the user it is ready. On macOS the window of the `npm run tauri dev` binary cannot be captured (it has no app bundle), so test a debug bundle instead: `npm run tauri build -- --debug --bundles app` (ignore its closing error about the missing updater signing key), then open `target/debug/bundle/macos/Sito.app`. Right-clicks, dropdowns and keys need full-screen control. The app works on the user's real folders: take back every test edit afterwards (and check the action log, `~/Library/Application Support/io.github.lukaszkalnik.sito/sito.db`), restore settings you changed (gap, view), and say what you could not test.
- **A slice you tested yourself is done.** Once your own real-app test passes (and any fix from it is in), set the slice to ✅ in its file and the roadmap without waiting for the user. A slice stays 🧪 only for the parts you could not test (e.g. another platform or a release); its file names them.
- **Never drop an observation or bug from testing.** Everything noticed while testing (by you or the user) is either fixed or written down to be fixed, never left only in the conversation or a test report: small bugs, inconsistencies, odd behaviour, unexplained test failures. Fixing it right away is fine, also when it lies outside the slice under test (its own commit, noted in the slice it belongs to, e.g. „Fixes from testing”). What is not fixed right away goes into a sub-slice of the slice under test (see [Where knowledge lives](#where-knowledge-lives)), into the file of a later slice that already covers it (as a point to fix, with a link back), or into a new slice (e.g. a cleanup slice collecting several), added to the roadmap.
- **Testing debug builds: build and start the app for the user.** When a slice is ready for testing (or a fix from testing is in), run `npm run tauri dev` yourself in the background instead of asking the user to start it, and tell them once the window is up. Restart it after Rust changes if it did not reload on its own.
- **Every GitHub release has a changelog in English**, written into `CHANGELOG.md` (one `## vX.Y.Z – YYYY-MM-DD` section per version) and committed with the version bump; the release workflow publishes that section as the release notes and refuses a tag without one. Write it from the user's perspective and at a high level (grouped as New / Improved / Fixed), not as a list of commits. Name what got better, not just that something did: not "performance improvements" but e.g. "UI responsiveness while loading a large photo collection" or "opening a photo in the viewer is near-instant in folders with tens of thousands of photos". Cover everything since the previous release tag (`git log vPREV..HEAD`), including slices that were never released. End each entry with links to the slices that implemented it (including their sub-slices), as absolute URLs so they also work in the GitHub release notes, e.g. `([slice 32](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/32-accept-photo.md), [32a](https://github.com/lukaszkalnik/sito/blob/main/docs/slices/32a-accept-test-fixes.md))`. In the same commit, set `release: vX.Y.Z` in the frontmatter of every slice the release ships for the first time.
- **Code style and architecture:** see [Code and architecture rules](#code-and-architecture-rules) below.
- **End-to-end tests** where possible: integration tests in `crates/core/tests/` run the full pipeline on `fixtures/`; UI flows are tested with Playwright against the Vite dev server with mocked Tauri commands (`ui/e2e/`). What only the real app shows (windows, plugins, threads, files on disk, restarts) is tested by driving the built app over WebDriver (`e2e-app/`, WebdriverIO: the app's embedded WebDriver on Windows and macOS, `tauri-driver` with WebKitWebDriver on Linux). A new test goes into the mocked suite unless it needs the real app; the real-app suite stays a handful of slow tests. Run them before pushing changes that touch the affected flow.
- **Local tool locations (Windows dev machine):** all toolchains live under `D:\Lukasz\tools` (C: is nearly full): Rust (`RUSTUP_HOME`, `CARGO_HOME`), Node, GitHub CLI, uv, npm cache/global prefix (`npm_config_cache`, `npm_config_prefix`), Playwright browsers (`PLAYWRIGHT_BROWSERS_PATH`), VS Build Tools. Never install large tools or caches on C:.
- **Low memory on the dev machine (7 GB RAM):** never run several heavy jobs at once (installers, Rust builds, browser tests). The user env var `CARGO_BUILD_JOBS=2` limits parallel rustc jobs locally (CI uses all cores).

## Code and architecture rules

Apply these rules both when **writing** and when **reviewing** code (including your own diff before committing). When touching existing code that breaks them, improve it in a separate `refactor:` commit rather than mixing it into a feature.

Lints enforce part of them, so CI fails on a violation: clippy (`Cargo.toml`, `clippy.toml`: functions over 50 lines, `_ =>` over enums, missing docs in `core`, `unwrap`/`expect`) and oxlint (`ui/.oxlintrc.json`: functions over 50 lines, files over 400 lines, nesting over 3, index keys, `!` assertions). Do not silence a lint to get green; fix the code, or use `#[expect(..., reason = "...")]` / an `oxlint-disable-next-line` comment with a reason where the rule truly does not fit.

### Structure

- **Package by feature first, then by layer.** Top-level folders/modules are features (`scan`, `timeline`, `series`, `reject`, `viewer`, ...), not technical kinds (`api/`, `utils/`, `types/`). Inside a feature, split by layer only when it grows:
  - **UI** (presentation): React components, CSS. Rust side: the feature's Tauri commands, events and protocols in `src-tauri/src/<feature>.rs` (submodules in `src-tauri/src/<feature>/`).
  - **Domain** (pure logic): types, rules, reducers, calculations. No I/O, no framework imports; this is where most unit tests live.
  - **Data** (I/O): SQLite, file system, Tauri `invoke`/`listen` wrappers (`ui/src/features/<name>/api.ts`), `localStorage`.
  - Allowed dependencies: UI uses Domain and Data; Data uses Domain; Domain uses neither.
  - Code shared by several features gets a module named for what it is, not a kind folder (`src-tauri/src/error.rs`, `protocol.rs`, `ui/src/shortcuts/`); app shell code (`lib.rs`, `window_fit.rs`, `smoke.rs`) stays at the top.
  - Across crates: `ui` calls `src-tauri`, which calls `core`. `core` (domain + data) depends on neither and never on Tauri.
- **Small, focused files.** One concept per file. Aim for < 300 lines of non-test code; past ~400 lines, split by sub-concept (Rust unit tests stay in the file's `#[cfg(test)]` module and do not count) (Rust: keep `foo.rs` and put submodules in `foo/`, no `mod.rs`). A large file is fine only when the domain genuinely is large and cohesive (e.g. a long `match` over many cases).
- **Small functions.** A function does one thing at one level of abstraction; aim for < 50 lines. Extract private helpers with descriptive names instead of comments explaining blocks.
- **Public surface stays minimal.** Rust: private/`pub(crate)` by default, re-export the intended API from `lib.rs`. TypeScript: export only what other modules use; no barrel files that re-export everything.

### Complexity

- **Low cyclomatic complexity and shallow nesting** (max ~3 levels). Prefer early returns / guard clauses, `?` in Rust, `let ... else`, iterator chains (`filter`, `map`, `fold`) and lookup tables over nested `if`/`for`.
- Replace boolean flag parameters with an enum or two functions.
- No clever code: readability beats brevity.

### Duplication

- Before writing a new function or type, **search for near-duplicates** (same shape, slightly different names or fields). In reviews, actively look for them.
- Extract a shared abstraction when the duplicates express the **same concept** and would change together; leave them separate when the similarity is accidental. Rule of thumb: extract on the third occurrence, or on the second if the logic is non-trivial.
- Frontend and backend types that mirror each other (command payloads, events) are defined once per side and kept in sync deliberately; consider generating TS types from Rust (`ts-rs`/`specta`) once they multiply.

### Types: make illegal states unrepresentable

- Model states with **enums / discriminated unions**, not combinations of booleans and optionals. Bad: `{ loading: boolean; error?: string; data?: T }`. Good: `type State = { kind: "idle" } | { kind: "loading" } | { kind: "error"; message: string } | { kind: "done"; data: T }`.
- Rust: enums with data (`enum Decision { Keep, Reject { moved_to: PathBuf } }`), exhaustive `match` (no `_ =>` catch-all over own enums, so new variants cause compile errors). TypeScript: discriminated unions with a `kind` field, exhaustive `switch` ending in an `assertNever(x: never)` check.
- **Newtypes** for values that must not be mixed up (`PhotoId(i64)`, `SeriesId`, durations vs. timestamps). Parse and validate at the boundary (`TryFrom`, constructors returning `Result`), then trust the type inside.
- **Dates and times:** EXIF times have no time zone. Keep them as `chrono::NaiveDateTime`, never convert through the machine's local time zone implicitly, and use distinct types for points in time and durations.
- Prefer immutable data: `readonly` fields/arrays in TS, no `mut` unless needed in Rust.

### Comments

- **Doc comments** (`///`, `//!`, `/** */`) say **what** a function, type or module does or represents: its contract, inputs, outputs, errors, units and invariants. They do **not** say where or by whom it is used; callers change and such comments go stale.
- **Inline comments** explain **why** (a non-obvious decision, a workaround, a platform quirk), never restate what the code does.
- Every public item in `core` has a doc comment. No commented-out code.

### Safe file operations

- Files are only ever **moved**, never deleted or overwritten. If the destination name exists, pick a new name.
- Files of the gallery are moved only through the exclusive move (`crates/core/src/reject/exclusive.rs`), which refuses an existing destination in the same system call; never with a bare `fs::rename`, which replaces it. Checking `exists()` first is for picking a free name, not the guarantee. A destination folder that is a symbolic link or a junction is refused.
- A move across drives (where `rename` fails) must copy, verify the copy (size + hash), and only then remove the original; otherwise fail visibly.
- Write the undo log entry **before** the move, in the same SQLite transaction as related changes, so a crash never leaves an untracked move.
- Handle paths as `Path`/`PathBuf`, never via lossy string conversion; support non-ASCII (Polish) names and long Windows paths.

### Scale and performance

- Assume galleries of 50 000+ photos. Never hold all decoded images in memory; stream or batch work.
- Modules that parse bytes from files (`tiff`, `raw`, `takeout/sidecar.rs`) turn on `clippy::indexing_slicing` and `clippy::arithmetic_side_effects` outside their tests: use `get(..)` and `checked_*` arithmetic, so a crafted file ends in an error, never in a panic or a wrapped number. A new parser module does the same. Every parser has a fuzz target in `fuzz/` (a new parser module gets one); after changing a parser, run its target for ten minutes (`fuzz/run.sh <target>`, macOS/Linux, nightly) and keep any finding as a regression input (see `fuzz/README.md`).
- A file from the gallery is never read whole without a size limit (`read_limited` in `crates/core/src/limited_read.rs`): its name says nothing about its size. Parsers check every offset and count against the file's length and cap block sizes.
- Keep IPC payloads small: send IDs and metadata, never image bytes (images go through the `thumb:`/`photo:` protocols).
- Long lists in the UI are virtualized. Long jobs are cancellable and throttle their progress events.

### Persistence (SQLite)

- Durable data (the action log) changes its schema only through numbered migrations (`PRAGMA user_version`, see `crates/core/src/actions.rs`); never edit an applied migration. Pure caches (the photo cache) may instead be emptied when their version changes, since they can be rebuilt.
- Multi-step changes (a move plus its undo entry, a batch of decisions) run in one transaction.
- SQL lives only in the data layer of `core`.

### Errors

- Commands return **error codes** (serializable enums), not English messages; the UI maps every code to a translated message in the translation files.
- Never swallow an error silently: show it to the user or log it.

### Security and privacy

- No network access except the checksum-verified model download and the signature-verified update check and download (Rust side only, see `docs/domain/updates.md`).
- Tauri capabilities and the CSP stay minimal; every new permission or allowed source needs a stated reason.
- The webview never navigates away from the app (`src-tauri/src/navigation.rs` refuses it); a link opens in the system browser, from the Rust side, with an address built or checked there. Commands and protocols take ids of the current scan, never paths (opening a folder is the one exception).
- Logs stay on the machine (the logger only runs in debug builds) and never contain image data.
- **Workflows:** every action is pinned to a full commit SHA with its version in a comment; every workflow declares `permissions`, as narrow as its jobs need; secrets go only to the step that needs them; release builds use `--locked` and restore no cache. Workflows pass `zizmor .github` (a CI job); `${{ }}` expressions never go straight into `run:` scripts, they come in through `env:`.

### Testing

- Test behaviour, not implementation details. The pure domain layer carries most of the tests.
- Frontend tests query by role, label or text (Testing Library), not by CSS class.
- **Tests and their helpers model the domain they check**, not whatever happens to match today: a series header is found as a series header of the grid, not as "every `h3` on the page". When a correct change breaks a test because the test leaned on such an accident, fix the test's model (scope it, name the concept, give it its own helper or selector), never bend the production code around the test. The same holds beyond tests: when something breaks because a structure does not say what it means, fix the structure; do not work around it where it showed up.
- Tests are deterministic: no `sleep`, no real clock or randomness (inject or fake them), file system work in temp dirs, never on real photo folders.
- **Consider all permutations and edge cases**, in unit tests, e2e tests and the computer-use tests in the real app alike: every combination of the inputs that matters (sizes of 0, 1, 2 and many; first, middle and last; neighbours of other kinds), sequences of operations and their inverses (doing and undoing in every order, e.g. join then take out, join then ungroup, cut then join back), interactions with neighbouring state (earlier edits, rejected photos, other cameras), other settings (gap, view mode), restarts, and both windows. List the cases before writing the tests.
- **Always fix a flaky test** as soon as it shows up, in its own `fix:` or `test:` commit; never just rerun it until it passes. Find the cause first: a flaky test often hides a real race in the app, which then gets a deterministic regression test.

### Accessibility

- Everything is usable by keyboard: native `<button>`/`<input>` elements, visible focus. Every shortcut is an action in `ui/src/shortcuts/keymap.ts` (an action may have several keys, the first one shown in labels; no key belongs to two actions, checked by a test); features bind their handlers with `useShortcuts` and never listen to `keydown` themselves.
- Icon-only controls have an `aria-label` from the translation file.

### Dependencies

- Add dependencies sparingly; check each license (it ends up in the third-party notices) and prefer well-maintained crates/packages.
- Commit lockfiles (`Cargo.lock`, `package-lock.json`).
- Every shipped dependency's license must be on a reviewed list: `about.toml` (Rust, checked by `cargo-about` in CI) and `ALLOWED_NPM_LICENSES` in `ui/build/thirdPartyNotices.ts` (npm, checked by every frontend build). Add a license there only after checking its terms. After changing Rust dependencies, run `npm run notices:rust` and commit `ui/notices/rust-crates.txt`; CI fails if it is stale.
- After changing dependencies, run `cargo audit` and `npm audit --omit=dev` (the Audit workflow also runs them on every push and weekly). A reported vulnerability is fixed, or the release waits.

### Rust best practices

- Errors: `thiserror` enums per module in `core`; propagate with `?`; no `unwrap`/`expect`/`panic!` outside tests. For a true invariant, use `#[expect(clippy::expect_used, reason = "...")]` on the item. `src-tauri` maps errors to serializable command error codes.
- Borrow over clone: take `&str`/`&Path`/`&[T]` in parameters, return owned values. Use `impl AsRef<Path>` / `impl IntoIterator` where it helps callers.
- Derive common traits (`Debug`, `Clone`, `PartialEq`, `Eq`, `Hash`, `Default`) where meaningful; implement `From`/`TryFrom` for conversions instead of ad-hoc `to_x` functions.
- Prefer iterators over index loops. Use `rayon` for CPU-heavy work. Never block an async command: run file and database work in `spawn_blocking` or the worker pool.
- Tauri commands are thin: parse input, call `core`, map the result. Long work runs off the main thread and reports progress via events. Shared state lives in `tauri::State` behind the narrowest lock possible; never hold a lock across an `await` or a long computation.

### TypeScript / React best practices

- Strict TS, no `any`, no non-null `!` assertions without a comment; validate untrusted data (Tauri responses, `localStorage`) in the data layer.
- Function components; components render, hooks hold logic. Move non-trivial logic into pure functions (reducers, selectors) next to the feature so it is testable without React.
- Derive values instead of storing them in state; keep state minimal and as local as possible. Use `useReducer` with a discriminated-union state for multi-step flows.
- Effects only for synchronizing with external systems (Tauri events, timers, DOM); always clean up listeners and subscriptions.
- Stable `key`s from IDs (never array indices for dynamic lists); memoize (`useMemo`, `useCallback`, `memo`) only where profiling or large lists justify it.
- All Tauri `invoke`/`listen` calls go through typed wrappers in the data layer, so components never call Tauri directly and e2e tests can mock them.

### Python

- Dev scripts (`scripts/`) follow PEP 8 with type hints.

## IDE tools (RustRover MCP)

When the `rustrover` MCP server is connected (`mcp__rustrover__*` tools; RustRover must be open on this project), prefer it over text tools for anything that needs code understanding, because it resolves symbols semantically instead of matching text:

- **Finding code:** `search_symbol` to locate a type, function or field; `get_symbol_info` for a symbol's signature, type and docs; `analyze_calls` for callers/callees instead of grepping for a name.
- **Refactoring:** `rename_refactoring` for renaming a symbol across files instead of editing each occurrence by hand.
- **Quick checks after an edit:** `get_file_problems` on the changed files for errors and warnings before running the full build. It does not replace the required `cargo fmt` / `cargo clippy` / `cargo test` and frontend checks before committing.
- **Keep using** Read/Edit/Write for reading and changing files, Grep/Glob for plain text or file-name searches (strings, comments, `pl.json` keys), and Bash for `cargo`/`npm`/`git` commands. Do not use the IDE's `reformat_file` (rustfmt and Prettier are the formatters of record) or `execute_terminal_command`.
- If the server is not connected, fall back to the text tools without asking.

## Tech stack

- **App shell:** Tauri 2 (Rust backend, system webview). Plugins: `dialog` (folder picker), `window-state` (window size and position), `log` (debug builds only).
- **Rust** (Cargo workspace: `crates/core` = `sito-core`, `src-tauri` = `sito`): `walkdir` (folder walk), `nom-exif` (EXIF), `image` + `jpeg-decoder` (decoding, downscaled JPEG decode for thumbnails), `blake3` (thumbnail cache keys), `chrono` (capture times), `rayon` (parallel reading), `rusqlite` with bundled SQLite (photo cache, action log), `thiserror` (error types), `serde` (IPC payloads). Planned: `ort` (ONNX Runtime; DirectML on Windows, CoreML on macOS, CPU fallback).
- **Frontend** (npm workspace `ui`): React 19, strict TypeScript, Vite, `i18next` + `react-i18next` (translations), `@tanstack/react-virtual` (virtualized timeline), `@tauri-apps/api` (IPC).
- **Tooling:** rustfmt, clippy (pedantic), oxlint, Prettier, Vitest + Testing Library + jsdom (unit tests), Playwright (e2e).

## Repository layout

```
sito/
├─ CLAUDE.md
├─ CHANGELOG.md       # release notes, one section per version (English)
├─ Cargo.toml         # Rust workspace (crates/core, src-tauri)
├─ package.json       # npm workspace (ui) + Tauri CLI
├─ crates/core/       # pure logic, no UI code
├─ src-tauri/         # thin layer: commands and progress events
├─ about.toml, about.hbs  # cargo-about: accepted Rust licenses, notices template
├─ ui/                # React + TypeScript
│  ├─ src/i18n/pl.json
│  ├─ build/          # Vite plugin writing THIRD-PARTY-NOTICES.txt
│  ├─ notices/        # generated Rust notices (committed)
│  └─ e2e/            # Playwright tests (mocked Tauri)
├─ e2e-app/           # WebdriverIO tests of the real app (specs/, support/)
├─ docs/domain/       # domain knowledge, one file per topic
├─ docs/ARCHITECTURE.md  # the stack and the layers explained for newcomers
├─ docs/ROADMAP.md    # work plan (vertical slices)
├─ docs/slices/       # one plan per slice (NN-name.md)
├─ docs/RELEASING.md  # how to build, release and install
├─ scripts/           # dev helper scripts (icon rendering)
├─ fuzz/              # cargo-fuzz targets for the file parsers (own workspace, nightly)
├─ fixtures/          # small test photos with known groups
└─ .github/workflows/
```

## Architecture

- `core` processes photos as a pipeline of stages (scan, group, analyse, score, store, act); each stage is its own feature module with pure logic separated from I/O. What each stage does is domain knowledge (see [Where knowledge lives](#where-knowledge-lives)).
- Image work decodes downscaled as early as possible and always respects the EXIF orientation.
- Derived data (metadata, embeddings, scores) is cached in SQLite keyed by file identity (path + size + mtime), so a rescan only processes new or changed files.
- Tunable values (thresholds, score weights) are settings, not constants scattered in code.
- **ML models** are not committed to the repo. They are downloaded on first launch and verified by checksum; check a model's license before adding it.

## CI (GitHub Actions)

- **Pull requests:** `cargo fmt --check`, `cargo clippy`, `cargo test`, plus frontend lint and build, on both `windows-latest` and `macos-latest`
- **E2E (real app)** (every push and pull request, except docs-only changes, `e2e-app.yml`): builds the e2e app and runs the smoke test (Linux, macOS) and the `e2e-app/` specs on Windows, Linux (Xvfb) and macOS; failures upload screenshots, the app's state and its log.
- **Fuzz** (weekly and by hand, `fuzz.yml`): every fuzz target for ten minutes on Linux, corpus kept in the Actions cache, findings uploaded as artifacts; also lints the fuzz crate.
- **Release** (`v*` tag or manual run): `tauri-action` builds a per-user NSIS installer (Windows) and a DMG (macOS); the Windows installer is smoke-tested (install, launch, open the viewer, uninstall; see `src-tauri/src/smoke.rs`) before the release is published with the tag's `CHANGELOG.md` section as its notes. Unsigned for now; macOS signing and notarization come later. See [docs/RELEASING.md](docs/RELEASING.md).

## Where knowledge lives

Think of it as a team's tools: this file is the coding handbook, `docs/domain/` is the wiki (Confluence), `docs/slices/` are the tickets (Jira) and `docs/ROADMAP.md` is the board.

Decisions about how the project is developed (workflow, rules, conventions) go into this file, not into Claude's private memory, so they are versioned and shared; a longer, self-contained procedure may instead become a project skill (`.claude/skills/`).

- **`CLAUDE.md` (always loaded):** how to write code for this project: stack, layout, layers, rules and workflow. No domain knowledge and no feature descriptions.
- **`docs/domain/` (read on demand):** what the app works on and how it behaves **today**, one file per topic, indexed in [docs/domain/README.md](docs/domain/README.md). Before planning or changing behaviour, read the index and the topic files the work touches.
- **`docs/slices/NN-name.md` (tickets):** one file per planned change, from the moment it is added (also drafts; loose ideas go into `docs/ideas/`). A slice holds the idea, candidate approaches and the approved plan; it links to domain files instead of repeating them. Plan each slice before implementing it by writing the plan straight into its file (not in plan mode); the user reviews it there. Once a slice is done its file is history: **move what it established into `docs/domain/`** in the same work, and do not keep the slice up to date afterwards (except for adding its `release`).
  - **Frontmatter:** every slice file starts with YAML frontmatter holding its `status` (the roadmap's emoji and word, e.g. `status: ✅ done`) and, once a release ships it, the first version that does (`release: v0.13.0`). Notes on the status (when it was tested, where its knowledge moved to) go in a line below the heading.
  - **Consider related future slices.** When planning or implementing a slice, read the concepts of related later slices (same files, same data, same kind of feature) and build the shared pieces generically now, so the later slice only adds its own part. Note in the later slice's file what it can build on.
  - **Fixes from testing.** A small fix for a problem found while testing a slice, implemented right away, stays in that slice: note it in the slice file (a short „Fixes from testing” section). A fix that is larger, needs its own plan, or is done later (e.g. after a release or in another session) gets a sub-slice of its own (e.g. `27a`, file `docs/slices/27a-name.md`), placed in the roadmap right after that slice. Every piece of work is documented in the slice it belongs to; never mix work of different slices in one slice file.
- **[docs/ROADMAP.md](docs/ROADMAP.md) (board):** only a table of links to the slices with each slice's status, never a description. Slices are small vertical slices, each testable in the running app. Slice numbers are permanent IDs (never renumbered; a new slice takes the next free number); the table's order decides what comes next. Keep the status in the roadmap and the slice file in sync.

## Commands

Run from the repo root unless noted.

```bash
npm install                          # install frontend deps and Tauri CLI
npm run tauri dev                    # run the desktop app (Vite dev server + Rust)
npm run tauri build                  # build installers (heavy; use CI instead, see docs/RELEASING.md)

cargo fmt --all --check              # Rust formatting
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace               # Rust unit + integration tests

npm run lint                         # oxlint + Prettier check (ui)
npm run typecheck -w ui              # TypeScript
npm test                             # Vitest unit tests (ui)
npm run e2e                          # Playwright e2e tests (ui, starts Vite)
npm run e2e:app:build:embedded       # build the app for the real-app e2e tests, with its embedded WebDriver (Windows, macOS)
npm run e2e:app:build                # the same without it, for tauri-driver (Linux)
npm run e2e:app                      # real-app e2e tests (needs the build; Linux also tauri-driver and WebKitWebDriver)
npm run build                        # frontend production build
npm run notices:rust                 # regenerate Rust license notices (needs `cargo install cargo-about --features cli`)
cargo audit                          # known vulnerabilities in Rust dependencies (needs `cargo install cargo-audit`)
npm audit --omit=dev                 # the same for the shipped npm packages
fuzz/run.sh <target> [seconds]       # fuzz one parser (macOS/Linux, nightly + cargo-fuzz, see fuzz/README.md)
```
