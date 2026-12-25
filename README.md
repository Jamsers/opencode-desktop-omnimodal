<p align="center">
  <a href="https://opencode.ai">
    <picture>
      <source srcset=".github/assets/logo-ornate-dark.svg" media="(prefers-color-scheme: dark)">
      <source srcset=".github/assets/logo-ornate-light.svg" media="(prefers-color-scheme: light)">
      <img src=".github/assets/logo-ornate-light.svg" alt="OpenCode logo">
    </picture>
  </a>
</p>
<p align="center">The open source AI coding agent.</p>
<p align="center">
  <a href="https://opencode.ai/discord"><img alt="Discord" src="https://img.shields.io/discord/1391832426048651334?style=flat-square&label=discord" /></a>
  <a href="https://www.npmjs.com/package/@opencode/cli"><img alt="npm" src="https://img.shields.io/npm/v/@opencode/cli?style=flat-square" /></a>
  <a href="https://github.com/anomalyco/opencode/actions/workflows/release.yml"><img alt="Build status" src="https://img.shields.io/github/actions/workflow/status/anomalyco/opencode/release.yml?style=flat-square&branch=dev" /></a>
</p>

<p align="center">
  <a href="README.md">English</a> |
  <a href="README.zh.md">简体中文</a> |
  <a href="README.zht.md">繁體中文</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.it.md">Italiano</a> |
  <a href="README.da.md">Dansk</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.pl.md">Polski</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.bs.md">Bosanski</a> |
  <a href="README.ar.md">العربية</a> |
  <a href="README.no.md">Norsk</a> |
  <a href="README.br.md">Português (Brasil)</a> |
  <a href="README.th.md">ไทย</a> |
  <a href="README.tr.md">Türkçe</a> |
  <a href="README.uk.md">Українська</a> |
  <a href="README.bn.md">বাংলা</a> |
  <a href="README.gr.md">Ελληνικά</a> |
  <a href="README.vi.md">Tiếng Việt</a>
</p>

[![OpenCode Terminal UI](services/site/public/v1/docs/assets/lander/screenshot.png)](https://opencode.ai)

---

### This Fork

This repository is **opencode-desktop-omnimodal**, a personal fork of [OpenCode](https://github.com/anomalyco/opencode) that adds omnimodal file ingestion to the desktop app: audio, video, and document files (the `file` input type OpenRouter defines) attachable by drag-and-drop or `@` file mentions, and read by models natively through OpenRouter the same way images are today. Aside from this fork's changes, the rest of this README describes stock OpenCode.

- **Scope** — OpenCode Desktop with OpenRouter only.
- **Upstream** — Tracks official OpenCode v2 releases, re-synced weekly. Since upstream v2.6 the desktop is OpenCode (Rune), a native Rust app; the fork's conversion and model-forwarding logic rides in the bundled CLI service.
- **Identity** — Versioned independently (starting at `1.0.0`) and installed as **OpenCode Omnimodal** (`ai.opencode.desktop.omnimodal`), so it co-installs beside official OpenCode. Updates come from this repository's own releases (a static fork feed plus a legacy `latest.yml` for pre-Rune installs) and never follow official OpenCode update channels.
- **Media conversion** — Conversion is on by default and runs in the CLI service before media is attached or read: images to short-side 1080 WebP q80, video to short-side 540 at 4 fps H.264 CRF 32 with AAC-LC 48k audio at 48 kHz, and audio to mono MP3 64k at 44.1 kHz. Metadata is preserved; only audio cover art is dropped. The 20 MiB ingestion cap is applied to the converted output. A composer chip toggles conversion per chat (Convert/Raw), and a key chip pins a specific saved API key per chat.
- **Not affiliated** — This fork is not built by the OpenCode team and is not affiliated with them in any way.

### Building from source

To use this fork, build it from source instead of installing official OpenCode:

```bash
bun install

# Windows x64 installer + update archive into packages/desktop/dist-omnimodal
# (needs Rustup for packages/desktop/rust-toolchain.toml, pwsh, and Bun on PATH)
bun --cwd packages/desktop ./script/build-omnimodal.ts
```

Set `OPENCODE_VERSION` to change the fork's version (default `1.0.0`).

### Releasing

Releases are cut with the fork's release script, which builds the Windows x64 installer,
publishes a GitHub release, and updates the fork's static update feed:

```bash
bun --cwd packages/desktop ./script/release-omnimodal.ts 1.0.2   # or --bump=patch
```

Release tags are namespaced `omnimodal-v<version>` (upstream's legacy `v1.x` tags occupy plain
`v1.x`), while the app version stays on the `1.x` line and is never reused. Windows builds
win-x64 only; there is no cross-platform attach.

The installation instructions below apply to official OpenCode releases.

### Installation

```bash
# YOLO
curl -fsSL https://opencode.ai/v2/install | bash

# Package managers
npm i -g @opencode/cli@latest      # or bun/pnpm/yarn
brew install anomalyco/tap/opencode-v2 # macOS and Linux (recommended, always up to date)
brew install opencode              # macOS and Linux (official brew formula, updated less)
sudo pacman -S opencode            # Arch Linux (Stable)
paru -S opencode-beta              # Arch Linux (Latest from AUR)
mise use -g opencode               # Any OS
nix run github:anomalyco/opencode  # Nix
```

> [!TIP]
> Remove versions older than 0.1.x before installing.

### Desktop App (BETA)

OpenCode is also available as a desktop application. Download it from [opencode.ai/download](https://opencode.ai/download).

| Platform              | Download                           |
| --------------------- | ---------------------------------- |
| macOS (Apple Silicon) | `opencode-desktop-mac-arm64.dmg`   |
| macOS (Intel)         | `opencode-desktop-mac-x64.dmg`     |
| Windows               | `opencode-desktop-win-x64.exe`     |
| Linux                 | `.deb`, `.rpm`, or `.AppImage`     |

```bash
# macOS (Homebrew)
brew install --cask opencode-desktop
```

To build OpenCode (Rune) from source or try `dev` desktop builds, see [`packages/desktop`](./packages/desktop).

#### Installation Directory

The install script installs OpenCode to `$HOME/.opencode/bin`.

### Agents

OpenCode includes two built-in agents you can switch between with the `Tab` key.

- **build** - Default, full-access agent for development work
- **plan** - Read-only agent for analysis and code exploration
  - Denies file edits by default
  - Asks permission before running bash commands
  - Ideal for exploring unfamiliar codebases or planning changes

Also included is a **general** subagent for complex searches and multistep tasks.
This is used internally and can be invoked using `@general` in messages.

Learn more about [agents](https://opencode.ai/docs/agents).

### Documentation

For more info on how to configure OpenCode, [**head over to our docs**](https://opencode.ai/docs).

### Contributing

If you're interested in contributing to OpenCode, please read our [contributing docs](./CONTRIBUTING.md) before submitting a pull request.

### Building on OpenCode

If you are working on a project that's related to OpenCode and is using "opencode" as part of its name, for example "opencode-dashboard" or "opencode-mobile", please add a note to your README to clarify that it is not built by the OpenCode team and is not affiliated with us in any way.

---

**Join our community** [Discord](https://discord.gg/opencode) | [X.com](https://x.com/opencode)
