## Fork Scope

This repository is `opencode-desktop-omnimodal`, a personal fork of OpenCode (upstream: `anomalyco/opencode`). Its only feature scope is omnimodal file ingestion for the OpenCode Desktop app with OpenRouter as the provider: audio, video, and document files (OpenRouter's `file` input type) attachable by drag-and-drop or `@` file mentions, and readable by agents through the Read tool the same way images are today.

- Keep changes minimal and constrained to that scope. Official upstream `v2.x.y` release tags are merged in weekly, so prefer small, leaf-level, additive edits (whitelist widenings, protocol-lowering branches) over restructuring upstream code, and keep fork deltas localized to as few files as possible.
- Desktop + OpenRouter is the only supported use case. Do not extend fork changes to other providers or the TUI; shared code that web also consumes may change when it falls out for free.
- When resolving conflicts against an upstream release, prefer upstream's version unless the conflict overlaps a fork change, then re-apply the fork delta on top.

## Upstream Sync

- The fork is rebased onto official release tags, not upstream development branches. The weekly sync fetches `upstream` tags and merges the newest `v2.x.y` release tag into `desktop-omnimodal`.
- Do not merge upstream `dev` or other development branches in place of a release tag.
- Upstream's community-governance workflows are disabled in the fork's GitHub Actions settings: `triage-close-prs`, `triage-close-issues`, `triage-compliance-close`, `triage-contributor`, `triage-pr-standards`, plus the legacy `close-prs`, `close-issues`, `compliance-close`, `docs-update`, `stats`, `notify-discord` (a GitHub-side toggle, no repo diff). They are upstream automation targeting `anomalyco/opencode`, and their scheduled failures email the owner — `triage-close-prs` fails with 403 because the fork's default workflow token is read-only, which is the intended posture. After an upstream merge, list the active workflows and disable any new upstream-governance ones; upstream renames these periodically, and disabling a file does not carry over to its replacement.

## Fork Build

- Build with `bun --cwd packages/desktop ./script/build-omnimodal.ts`; release with `bun --cwd packages/desktop ./script/release-omnimodal.ts <version>` (`--bump=patch` follows the last `omnimodal-v*` tag). `OPENCODE_VERSION` sets the fork's product version; it starts at `1.0.0` and never follows upstream's `2.x` numbering. Release tags are `omnimodal-v<version>`: upstream's legacy `v1.x` tags saturate plain `v1.x`, and the fork never reuses upstream version numbers.
- Since upstream v2.6 the desktop is OpenCode (Rune), a native Rust app in `packages/desktop` (`apps/desktop`, thin exe + `opencode-desktop.dll`, `apps/installer` setup). The old Electron shell, `packages/app`, `packages/gui-plugins`, and `packages/session-ui` are deleted upstream; fork UI hunks there dropped with them. The fork's remaining surface is the bundled CLI service (core/ai/util conversion and model forwarding) plus the release identity below.
- The build stamps the crate version (`apps/desktop/scripts/set-crate-version.sh`) and swaps the dev-channel icon for the fork's blue-O art (`packages/desktop/icons/omnimodal/`), restoring both afterwards so the tree stays clean. It needs a Rustup toolchain (`packages/desktop/rust-toolchain.toml`), `pwsh`, and Bun on PATH; the cargo build is the long step.
- Fork identity is env-driven at compile time, no upstream source edits: `OPENCODE_RUNE_WINDOW_TITLE="OpenCode Omnimodal"`, `OPENCODE_RUNE_BUNDLE_ID=ai.opencode.desktop.omnimodal`, `OPENCODE_RUNE_URL_SCHEME=opencode-omnimodal`, so the installer lands in its own product-named folder beside official installs. `packages/cli` still builds with `OPENCODE_CHANNEL=latest` (any other channel registers its background service under a different name and the desktop hangs waiting for `service.json`) and `--skip-web-ui`.
- The Rune build channel is `local` on purpose: named channels (stable/dev) check the official `opencode.ai` update feed and would overwrite the fork with an official build. Auto-update instead polls the fork's own static ReleaseV1 manifest (`releases/opencode/desktop-rune/dev.json` on the `gh-pages` branch, served via raw.githubusercontent), published by the release script on every release; builds opt in with the compile-time `OPENCODE_RUNE_UPDATE_SERVICE_URL` env, which also relaxes Authenticode publisher verification in `features/updater` (fork builds are unsigned; the feed is HTTPS + SHA-256 manifest verified). Sidecar engines (browser/office) stay fail-closed on `local`. Each release also publishes an electron-updater `latest.yml` pointing at the setup exe, so legacy Electron (<=1.15) clients can still check for updates and migrate — the Rune installer accepts electron-updater's `--updated` flag. Never point the fork at official update feeds or reuse official version numbers.
- Fork and official installs share one background service by design; whichever app launches swaps the service to its own bundled CLI version. Do not add fork changes to make them co-run.

## Fork Delta Map

Weekly merges overlap these fork-owned paths; prefer upstream's text and re-apply the fork hunk.

- **Conversion engine + Read hook**: `packages/util/src/media-{spec,cache,convert}.ts`, `packages/core/src/media-convert.ts`, `packages/core/src/tool/read-filesystem.ts`, `packages/core/src/{instance.ts,plugin/internal.ts}`, `packages/core/test/{session-prompt.test.ts,session-owned.test.ts,fixture/prompt-location.ts}`, `packages/core/src/session/prompt.ts` + `packages/core/src/tool/plugin/read.ts` (per-chat `mediaConversion` session override; shared preference stays the default). **Rune composer chips** (credential pin + conversion toggle, key dialog, metadata mirror): `packages/desktop/apps/desktop/src/omnimodal.rs`, toolbar wiring in `shell/view/composer/toolbar.rs`, events hook in `session/events/mod.rs`, kit methods in `crates/opencode-kit/src/client.rs`. Chips show on existing sessions only (drafts keep defaults).
- **Model forwarding**: `packages/ai/src/{media.ts,protocols/openai-chat.ts,providers/openrouter.ts}`, `packages/ai/package.json` (`./utils/media-type` export for core's mime/model-request/read), `packages/core/src/{model-resolver.ts,session/{model-request,compaction}.ts}`, `packages/core/src/session/runner/{model.ts,to-llm-message.ts}`, `packages/schema/src/session*.ts` (per-chat credential key, any provider; `mediaConversion` per-chat override). Note: `packages/ai-rs` is upstream's Rust port for `cli-rs`, which the fork does not build; fork protocol hunks land in `packages/ai` only.
- **Identity/release**: `packages/desktop/script/{build,release}-omnimodal.ts` (env-driven Rune identity, crate-version stamp and icon swap restored after build), `packages/desktop/icons/omnimodal`. No upstream desktop source edits.
- **Shared state**: `<data>/media-convert.json` (global conversion toggle, default on) and `<data>/media-cache/` (content-keyed conversions; the 20 MiB ingestion cap applies to the converted output). Both are shared by the desktop and the CLI service.
- **Worktree remove/refresh (FORK, drop when upstream fixes)**: `packages/core/src/worktree.ts` — remove invalidates every cached Location ref for the directory before `git worktree remove` (Windows locks a held cwd/watcher otherwise), falls back to deleting the leftover directory itself (retried while handles release) when git cannot, and refresh prunes managed rows a successful listing no longer returns (a failed listing never prunes). If upstream evicts Locations and prunes undiscovered worktrees itself, prefer upstream and remove these hunks. (The new-session picker hunk dropped with upstream's Rune rewrite.)
- **Persistent MCP disabled flag (FORK, drop when upstream fixes)**: `packages/schema/src/config.ts` (`Config.Patch.mcp`), `packages/core/src/config.ts` (writes the global config `disabled` flag), generated TS clients, the settled-toggle hook in `packages/desktop/features/mcp/src/lib.rs` (`on_toggle_persist`, defaulted no-op upstream) and its adapter in `packages/desktop/apps/desktop/src/dialogs/mcp.rs`. If upstream persists a disabled flag, prefer upstream and remove these hunks.

- After changing the public Protocol or Server `HttpApi`, run `bun run generate` from `packages/client` (it also regenerates the Rust client's API files in `packages/cli-rs`, which needs `rustfmt`). Do not edit generated client files directly.
- When adding or changing public `HttpApi` routes, check whether they belong in `CodeModeApi.allowed` (`packages/core/src/codemode/api.ts`) and run `bun run generate:api-skill` from `packages/core` (`bun run generate` in `packages/protocol` runs it too).
- Keep `@opencode/ai` (`packages/ai`) and `opencode-ai` (`packages/ai-rs`) in sync at all times; see `packages/ai/AGENTS.md` and `packages/ai-rs/AGENTS.md`.
- Keep runtime dependencies directed from Schema to Core and Protocol, then from Core and Protocol to Server. Client runtime code may depend on Schema and Protocol but never Core or Server; `sdk` composes Client, Core, and Server.
- This repository does not use Changesets. Do not add `.changeset` files; follow the existing release workflow instead.
- The default branch in this repo is `desktop-omnimodal`.
- Default new branches and worktrees to `desktop-omnimodal`, or `origin/desktop-omnimodal` when the local ref is unavailable, and default pull requests to target `desktop-omnimodal`. Use another base or target branch when the requester explicitly instructs it.
- Local `main` ref may not exist; use `desktop-omnimodal` or `origin/desktop-omnimodal` for diffs.

## Live TUI Testing

- Run `bun run dev:live` from a development worktree to test its TUI against the currently elected `opencode` background server and live sessions.
- Pass a directory after the script when needed, for example `bun run dev:live /path/to/project`.
- The script discovers the server with `opencode service status`, injects its private local credential from `opencode service get password`, and uses the `dev` TUI storage channel so tabs and other client-local state match the installed client.
- Prefer `dev:live` over plain `bun run dev` for this workflow. An implicit managed-service connection may replace the live server when the worktree client version differs; explicit `--server` warns and continues without replacing it.

## Desktop (OpenCode Rune)

- `packages/desktop` is a self-contained Rust/Rune Cargo workspace (native desktop app, WebGPU browser app, Windows installer, and shared Rune crates) with its own `Cargo.toml`, `Cargo.lock`, `AGENTS.md`, `ARCHITECTURE.md`, and `scripts/guardrails.sh` / `scripts/guardrails.ps1`.
- Always run Cargo commands and Rune scripts with working directory set to `packages/desktop` (for example, `cd packages/desktop && cargo run -p opencode-desktop` or `cd packages/desktop && pwsh scripts/guardrails.ps1`). Never pass `--manifest-path packages/desktop/Cargo.toml` from the monorepo root: Rune's `.cargo/config.toml` and workspace scripts expect `packages/desktop` as the current working directory.
- Read `packages/desktop/AGENTS.md` before making changes inside `packages/desktop`.
- Compiling `packages/cli` (`bun run build` / `bun run build:node`) embeds the Rune Web bundle from `packages/desktop/target/web`: build it first with `cd packages/desktop && pwsh scripts/web.ps1 -NoServe`, set `OPENCODE_WEB_DIR` to a prebuilt bundle, or pass `--skip-web-ui` for a headless CLI build.

## TUI Stories

- When a user asks for a TUI story, add a fixture-driven story under `packages/tui/src/feature-plugins/system/storybook` and register it in `index.tsx`.
- Render the real production component rather than a visual copy. Keep submissions and other side effects local to the story so it is safe to explore repeatedly.
- Expose the meaningful state dimensions through story keybindings and list them in `StoryFooter`; include a reset command when combinations can leave the fixture in a confusing state.
- Run a specific story with `OPENCODE_STORY=<story-id> bun run dev:live` from the development worktree, and exercise narrow and wide terminal sizes when layout is relevant.

## TUI Theme Tokens

- Choose theme tokens by semantic role, not by their current color. Do not use raw `theme.hue` values or borrow an unrelated semantic token to achieve a preferred appearance.
- Use `text.feedback` and `background.feedback` only for outcome or status feedback such as errors, warnings, success messages, and informational messages. Use `formfield` states for form-control text, ordinals, and selection markers, and `action` states for actions.
- If the theme does not expose a token for the required semantic role, extend the theme schema, defaults, resolution, and types with that role before using it in a component. Do not repurpose the nearest-looking existing token.
- When changing the public theme token surface, verify the built-in light and dark defaults and the custom-theme fallback path in addition to the affected TUI component.

## Branch Names

Use a short branch name of at most three words, separated by hyphens. Do not use slashes or type prefixes such as `feat/` or `fix/`.

Examples: `session-recovery`, `fix-scroll-state`, `regenerate-sdk`.

## Commits and PR Titles

Use conventional commit-style messages and PR titles: `type(scope): summary`.

Valid types are `feat`, `fix`, `docs`, `chore`, `refactor`, and `test`. Scopes are optional and must be a single `[a-zA-Z0-9-]+` package or area name (for example `core`, `opencode`, `tui`, `desktop`, `ui`, `sdk`, or `plugin`). Do not use comma-separated or multi-package scopes such as `feat(tui,desktop):` — pick the primary package or omit the scope.

Examples: `fix(tui): simplify thinking toggle styling`, `docs: update contributing guide`, `chore(sdk): regenerate types`.

## Pull Requests

- Before opening or updating a PR, load the `pull-request` skill in `.opencode/skills/pull-request`.
- Keep PR descriptions brief: explain the change and how you verified it.
- `fix`, `chore`, and `test` PRs must reference an existing issue (`Closes #<number>` or `Fixes #<number>`) in the PR description; `feat`, `docs`, and `refactor` PRs are exempt.
- Keep each PR focused on one logical change. Split large or multi-feature diffs before opening; review automation closes oversized multi-feature PRs.
- For UI changes, include before/after screenshots or a short recording when practical.

## Style Guide

### General Principles

- Keep things in one function unless composable or reusable
- Validate unknown values once at the boundary that owns them. Pass typed values inward instead of repeating `typeof value === "object"` and property-existence checks. Do not defensively revalidate values already guaranteed by a schema, constructor, or internal type.
- Do not extract single-use helpers preemptively. Inline the logic at the call site unless the helper is reused, hides a genuinely complex boundary, or has a clear independent name that improves the caller.
- Before adding complexity for a speculative or vanishingly unlikely race or security edge case, explain the concrete failure mode, likelihood, and complexity cost to the user and get their buy-in. Do not silently expand scope for theoretical robustness.
- Avoid `try`/`catch` where possible
- Avoid using the `any` type
- Use Bun APIs when possible, like `Bun.file()`
- Rely on type inference when possible; avoid explicit type annotations or interfaces unless necessary for exports or clarity
- Prefer functional array methods (flatMap, filter, map) over for loops; use type guards on filter to maintain type inference downstream
- In `src/config`, follow the existing self-export pattern at the top of the file (for example `export * as ConfigAgent from "./agent.js"`) when adding a new config module.
- In Effect generators, bind services to named variables before calling methods. Do not use nested service yields such as `yield* (yield* Foo.Service).bar()`.

Reduce total variable count by inlining when a value is only used once.

```ts
// Good
const journal = await Bun.file(path.join(dir, "journal.json")).json()

// Bad
const journalPath = path.join(dir, "journal.json")
const journal = await Bun.file(journalPath).json()
```

### Destructuring

Avoid unnecessary destructuring. Use dot notation to preserve context.

```ts
// Good
obj.a
obj.b

// Bad
const { a, b } = obj
```

### Imports

- Never alias imports. Do not use `import { foo as bar } from "..."` or renamed imports like `resolve as pathResolve`.
- Never use type-position `import("...")` references such as `Schema.declare<import("@opencode/plugin/effect/plugin").Plugin["effect"]>`. Only when two imports genuinely collide on a name and no other option exists, an aliased type import (`import type { Plugin as PluginDefinition } from "..."`) is permitted as a last resort — still strongly preferred not to.
- Never use star imports. Do not use `import * as Foo from "..."` or `import type * as Foo from "..."`.
- If a namespace-style value is needed, import the module's own exported namespace by name, for example `import { Project } from "@opencode/core/project"`, then reference `Project.ID`.
- Prefer dynamic imports for heavy modules that are only needed in selected code paths, especially in startup-sensitive entrypoints. Destructure dynamic import bindings near the top of the narrowest scope that needs them so they read like normal imports. Avoid inline chains such as `await import("./module").then((mod) => mod.value())` or `(await import("./module")).value()`. Keep branch-specific imports inside the branch that needs them to preserve lazy loading.

### Variables

Prefer `const` over `let`. Use ternaries or early returns instead of reassignment.

```ts
// Good
const foo = condition ? 1 : 2

// Bad
let foo
if (condition) foo = 1
else foo = 2
```

### Control Flow

Avoid `else` statements. Prefer early returns.

```ts
// Good
function foo() {
  if (condition) return 1
  return 2
}

// Bad
function foo() {
  if (condition) return 1
  else return 2
}
```

### Complex Logic

When a function has several validation branches or supporting details, make the main function read as the happy path and move supporting details into small helpers below it.

```ts
// Good
export function loadThing(input: unknown) {
  const config = requireConfig(input)
  const metadata = readMetadata(input)
  return createThing({ config, metadata })
}

function requireConfig(input: unknown) {
  ...
}
```

- Keep helpers close to the code they support, below the main export when that improves readability.
- Do not over-abstract simple expressions into many single-use helpers; extract only when it names a real concept like `requireConfig` or `readMetadata`.
- Do not return `Effect` from helpers unless they actually perform effectful work. Synchronous parsing, validation, and option building should stay synchronous.
- Prefer Effect schema helpers such as `Schema.UnknownFromJsonString` and `Schema.decodeUnknownOption` over manual `JSON.parse` wrapped in `Effect.try` when parsing untrusted JSON strings.
- Add comments for non-obvious constraints and surprising behavior, not for obvious assignments or control flow.

### Schema Definitions (Drizzle)

Use snake_case for field names so column names don't need to be redefined as strings.

```ts
// Good
const table = sqliteTable("session", {
  id: text().primaryKey(),
  project_id: text().notNull(),
  created_at: integer().notNull(),
})

// Bad
const table = sqliteTable("session", {
  id: text("id").primaryKey(),
  projectID: text("project_id").notNull(),
  createdAt: integer("created_at").notNull(),
})
```

### Experimental API

- An experimental endpoint lives at `/api/experimental/<group>/...`, its OpenAPI identifier is `experimental.<group>.<method>`, and it lands in the SDK as `client.experimental.<group>.<method>`. Its description says "Experimental: may change without compatibility guarantees."
- `packages/protocol/test/experimental-identifiers.test.ts` enforces the path and identifier match in both directions; the SDK namespace follows from the path.
- An experimental field or parameter on a stable endpoint goes under an `experimental` key (`experimental.<name>`), the same way config does (`config.experimental.*`).
- New endpoints and new default behaviors start experimental.
- To graduate one, move the route out of `/api/experimental`, drop the `experimental.` prefix, and note it in `CHANGELOG.md`.
- Experimental HTTP routes change without aliases: rename or remove the route, then update the callers.
- A breaking move of shipped SDK or plugin API (including moving it under `experimental`) keeps the old path and type names as deprecated aliases of the new ones until the next minor, each marked `@deprecated` with the replacement and "Removed in the next minor". Generated SDK moves get them from the codegen (`compile(..., { aliases: true })` in `packages/client/script/generate.ts`), not by hand.
- Experimental plugin hooks are named `experimental.*` (`experimental.ws.handshake`).

### Feature Flags

- When you open a PR, decide whether the change needs a flag: new user-visible behavior, risky core changes, and anything not ready to release get one; fixes, refactors, docs and tests do not.
- Gate risky behavior, or behavior that lands over several PRs, with a key and a description in `packages/schema/src/config/flag.ts`, and read it with `Flag.enabled("<key>")` from `@opencode/core/flag`.
- Flags default to on in local and dev builds and off in releases, except `optInOnly` flags (such as `todo`), which require an explicit `OPENCODE_FLAGS=<key>` or `experimental.<key>: true` in every build.
- Say in the PR body which flag guards the change. The reserved switches `OPENCODE_FLAGS=all` and `experimental.all_flags: true` skip opt-in-only flags; use `all,-<key>` or `experimental.<key>: false` to opt out within the respective source.
- Ship a feature by deleting its flag and the checks that read it.

## Testing

- In `packages/core` and `packages/server`, unit tests are opt-in—the user decides when to add them. Skip permanent unit tests by default; only add one when asked or clearly warranted (security/auth boundary, durable state, or public contract).
- Verify changes by running the code or throwaway scripts, not by committing tests. Prefer `bun -e` (no file written); if you write a script, delete it when done and never commit it.
- When a change breaks an existing test, don't blindly rewrite it to pass: fix clear regressions, raise seemingly unintentional behavioral changes to the user, update the test only when the contract intentionally changed, or ask to delete it if obsolete.
- Prefer `@anomaly/tear` over large unit tests for stateful concurrency, restart, or lifecycle models.
- When writing or editing tests: confirm a new test fails before the fix, avoid mocks (`globalThis.*` only as a last resort), and test the actual implementation without duplicating logic.
- Tests cannot run from repo root (guard: `do-not-run-tests-from-root`); run from package directories such as `packages/core`.
- Before writing or changing tests, read the matching skill in `.opencode/skills`: `unit-tests` (bun test) or `tui-tests` (OpenTUI renderer tests). They cover what has made tests slow or flaky in CI.

## Checks

- While iterating on a change, don't run compile checks (`cargo check`, `clippy`, `bun typecheck`) or guardrail scripts. The build or run that produces what you're looking at is the only compile needed. Run checks and guardrails once, when preparing a PR.
- Run `bun run check` from the repository root as the canonical full lint and type-check verification.
- When changing files in UI packages (`packages/ui`), also run `bun run lint:changed`. `bun run check` does not run it, while CI's `typecheck` job runs `bun run lint:changed HEAD^1` and fails on warn-level `anti-slop` oxlint diagnostics.
- During focused iteration, run `bun typecheck` from the affected package directory (for example, `packages/core`). Never run `tsc` directly.
- Local `typecheck` scripts use `bun check`. CI and package publishing run `typecheck:tsc`, which uses the official TypeScript compiler (`@typescript/native`). When the two disagree, `tsc` is the source of truth; reproduce with `bun run typecheck:tsc` from the package directory.
- `bun check` aims to match TypeScript 7.1, not the `7.0.2` that `process.versions.typescript` reports (oven-sh/bun#46536). When `bun check` and `tsc` from the pinned `@typescript/native` report different errors, file a minimal, dependency-free repro at https://github.com/oven-sh/bun/issues, with the output of both. `bun check` writes no declaration files, so declaration-emit errors such as TS5088 or TS2883 are expected to appear only in `tsc`; do not report those.

## Plugin Loading

- Plugins load asynchronously. Server handlers never wait for them (`Plugin.awaitActivation`), never retry until something appears, and never turn slow plugins into a timeout or 503. This applies to reads and to actions such as `generate.*`, `rpc.call`, `vcs.init` and `websearch.query`.
- The server answers with what is loaded now: lists may be empty or partial on a cold Location, and an action whose model, provider or RPC hasn't loaded yet fails with not-found. That is expected, not a bug to fix on the server.
- Clients are responsible for making sure what they need is loaded before they call. Long-lived clients refresh on the matching `*.updated` event (`model.updated`, `agent.updated`, `skill.updated`, `integration.updated`, `plugin.updated`, ...). One-shot clients (CLI commands, ACP, SDK callers) wait on their side, for example by polling `plugin.list` or the entry they need. See `packages/cli/src/services/plugin-startup.ts`.
- Running the hooks that are registered and waiting for their result is fine (for example `hooks.trigger("session", "http.request", ...)`). What is not allowed is waiting for plugins to load first: if the plugin that adds a hook hasn't loaded yet, the call runs without that hook.

## Session Core

- Keep durable events minimal: record irreducible new facts and do not repeat state derivable by folding the ordered aggregate history. Enrich projections and read models with previous or derived state when consumers need self-contained views.
- Keep durable prompt admission separate from model execution. `Session.prompt(...)` publishes `session.inbox.enqueued`, whose projection inserts one durable `session_inbox` row, before scheduling advisory `SessionExecution.wake(sessionID)` unless `resume: false` requests admit-only behavior. Delivery publishes `session.inbox.delivered`; its projection consumes the inbox row and inserts the visible message in the same transaction. `session_inbox` stores only unconsumed work.
- Reusing a Session ID adopts the existing Session. Reusing a user or synthetic inbox item ID is idempotent when Session and type match: the first admission wins and the retried payload, metadata, and delivery mode are ignored, whether the item is still pending or already delivered (reconciled from the projected message without retained enqueue history). Cross-Session or cross-type reuse fails. Control items keep their operation-specific conflict behavior.
- Keep `SessionExecution` process-global and Session-ID based. Its local implementation owns the process-local Session coordinator and discovers placement through `SessionStore` plus `LocationServiceMap.get(session.location)` only when a drain starts; no layer should take a Session ID. Interruption targets the active process-local ownership chain for that Session; interruption of a known but idle or locally unowned Session is a no-op, while the public API rejects an unknown Session.
- Keep `SessionRunner`, model resolution, tool registry, permissions, and filesystem Location-scoped. Omitted `Location.workspaceID` means implicit-local placement; explicit workspace identity remains reserved for future placement semantics.
- Each step is one explicit `llm.stream` call that continues from reloaded history. Do not add an in-memory tool loop.
- Keep local Session drains process-local until clustering is implemented. `SessionRunCoordinator` joins explicit same-Session resumes, coalesces prompt wakeups, and allows different Sessions to run concurrently. A write-ahead execution claim marks a process-local busy period for restart recovery: terminal completion, failure, or user interruption releases it, while shutdown interruption and process death preserve it. Startup recovery resumes claimed Sessions with durable per-execution attempt accounting. Running subagent Jobs own recovery of the children they represent. The claim is a recovery marker, not clustered ownership, fencing, or an exactly-once guarantee.
- Keep delivery vocabulary explicit. Prompts steer by default. At safe step boundaries, steered compaction takes priority up to the first steered move control; other steers retain enqueue order. At an idle boundary, steers take priority; otherwise exactly one queued item delivers before the runner reevaluates continuation. Inbox items may be cancelled or changed between queue and steer before delivery. Promoting new user input resets the selected agent's step allowance; a batch of steers resets it once.
- One step is one logical LLM call; its durable record covers only the model-visible span. Do not write "provider turn", and do not use bare "turn" for a single call: "turn" is reserved for the future assistant-turn unit containing all steps from prompt promotion until the session would go idle.
- Keep event replay ownership separate from clustered Session execution ownership.
