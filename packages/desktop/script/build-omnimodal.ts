#!/usr/bin/env bun

// Builds the omnimodal fork as its own product on top of upstream's Rune desktop
// (packages/desktop is a Rust workspace since v2.6): the CLI is a normal OpenCode build
// (it shares the user's background service and data with official installs), while the
// desktop carries the fork's title, bundle id and URL scheme so its installer co-installs
// beside official OpenCode.
//
//   bun ./script/build-omnimodal.ts            # win-x64 installer + update archive
//
// OPENCODE_VERSION sets the fork's product version (default 1.0.0); it never follows
// upstream's 2.x numbering. Windows x64 only: cargo and the installer packaging are
// host-native, and win-x64 is the fork's only published desktop target.
//
// The Rune build channel is `local`: release builds on a named channel (stable/dev)
// check the official opencode.ai update feed, which would overwrite the fork with an
// official build. The updater instead polls the fork's own static manifest feed
// (OPENCODE_RUNE_UPDATE_SERVICE_URL, published by release-omnimodal.ts to the gh-pages
// branch). Sidecar engines (browser/office) stay fail-closed on `local`.

import { $ } from "bun"
import path from "node:path"

const desktop = path.resolve(import.meta.dirname, "..")
const root = path.resolve(desktop, "../..")
const out = path.join(desktop, "dist-omnimodal")

if (process.platform !== "win32") throw new Error("The omnimodal Rune build is win-x64 only (run it on Windows)")

const version = Bun.env.OPENCODE_VERSION ?? "1.0.0"

// Files the build stamps or rebrands in place; restored afterwards so the tree stays
// clean. The crate version stamp makes `opencode-desktop --version` report the fork
// version; the icon swaps give the shipped exe and toast the fork's blue-O art.
const stamped = [
  path.join(desktop, "apps/desktop/Cargo.toml"),
  path.join(desktop, "Cargo.lock"),
  path.join(desktop, "apps/desktop/assets/icon-dev/icon.ico"),
  path.join(desktop, "apps/desktop/assets/icon-dev/art-512.png"),
]
const iconSource = path.join(desktop, "icons/omnimodal")
const backups = new Map<string, Uint8Array>()
for (const file of stamped) backups.set(file, await Bun.file(file).bytes())
try {
  await build()
} finally {
  for (const [file, bytes] of backups) await Bun.write(file, bytes)
}

async function build() {
  process.env.OPENCODE_VERSION = version
  process.env.OPENCODE_CHANNEL = "latest"
  process.env.OPENCODE_TARGET = "windows-x64-baseline"
  await $`bun run script/build.ts --skip-web-ui`.cwd(path.join(root, "packages/cli"))

  const cli = (
    await Array.fromAsync(new Bun.Glob("cli-windows-x64*/bin/opencode.exe").scan({ cwd: path.join(root, "packages/cli/dist") }))
  )[0]
  if (!cli) throw new Error("CLI build produced no windows-x64 binary under packages/cli/dist")

  await Bun.write(stamped[2]!, await Bun.file(path.join(iconSource, "icon.ico")).bytes())
  await Bun.write(stamped[3]!, await Bun.file(path.join(iconSource, "icon.png")).bytes())

  Object.assign(process.env, {
    OPENCODE_RUNE_VERSION: version,
    OPENCODE_RUNE_BUILD_CHANNEL: "local",
    OPENCODE_RUNE_WINDOW_TITLE: "OpenCode Omnimodal",
    OPENCODE_RUNE_BUNDLE_ID: "ai.opencode.desktop.omnimodal",
    OPENCODE_RUNE_URL_SCHEME: "opencode-omnimodal",
    OPENCODE_RUNE_BUNDLE_CLI: "0",
    // Fork update feed (static ReleaseV1 manifest on the gh-pages branch; see
    // release-omnimodal.ts). Non-unified on purpose: the path does not end in
    // /update or /api, so the updater speaks ReleaseV1 (static JSON), not the
    // official UnifiedApi.
    OPENCODE_RUNE_UPDATE_SERVICE_URL: "https://raw.githubusercontent.com/Jamsers/opencode-desktop-omnimodal/gh-pages/releases",
    CARGO_INCREMENTAL: "0",
  })

  await $`bash apps/desktop/scripts/set-crate-version.sh ${desktop} ${version}`.cwd(desktop)

  const stageOut = path.join(out, "stage-out")
  await $`pwsh -NoProfile -File apps/installer/scripts/package.ps1 -Out ${stageOut} -Profile release-thin -Arch x64 -StageOnly -NoPgo`.cwd(
    desktop,
  )
  const stage = path.join(stageOut, "stage")
  await Bun.write(path.join(stage, "opencode-cli.exe"), Bun.file(path.join(root, "packages/cli/dist", cli)))
  await Bun.write(path.join(stage, "opencode-cli.version"), `${version}\n`)

  const entries = (await Array.fromAsync(new Bun.Glob("*").scan({ cwd: stage }))).sort()
  const tar = path.join(out, "payload.tar.zst")
  await $`${"C:/Windows/System32/tar.exe"} --format paxr --zstd --options zstd:compression-level=3,zstd:threads=0 -cf ${tar} -C ${stage} -- ${entries}`

  await $`pwsh -NoProfile -File apps/installer/scripts/package.ps1 -Out ${out} -Profile release-thin -Arch x64 -Payload ${tar}`.cwd(
    desktop,
  )

  const setup = path.join(out, `OpenCode-Rune-${version}-windows-x64-setup.exe`)
  if (!(await Bun.file(setup).exists())) throw new Error(`Installer packaging produced no setup exe at ${setup}`)
  await Bun.write(path.join(out, "opencode-desktop-omnimodal-win-x64.exe"), Bun.file(setup))
  await Bun.write(path.join(out, "opencode-desktop-omnimodal-win-x64.tar.zst"), Bun.file(tar))

  console.log(`\nOpenCode Omnimodal ${version} (win-x64) built in ${out}`)
}
