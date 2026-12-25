#!/usr/bin/env bun

// Releases the omnimodal fork: builds the Rune desktop (script/build-omnimodal.ts) and
// publishes the setup exe and update archive to a GitHub release tagged
// omnimodal-v<version> on this repository, plus the static update manifest the Rune
// updater polls (gh-pages branch). Fork versions stay on the 1.x line and never reuse
// upstream's 2.x numbers.
//
//   bun ./script/release-omnimodal.ts 1.16.0
//   bun ./script/release-omnimodal.ts --bump=patch

import { $ } from "bun"
import path from "node:path"

const desktop = path.resolve(import.meta.dirname, "..")
const REPO = Bun.env.GH_REPO ?? "Jamsers/opencode-desktop-omnimodal"
const explicit = process.argv.slice(2).find((arg) => !arg.startsWith("--"))
const bump = process.argv.find((arg) => arg.startsWith("--bump="))?.slice("--bump=".length)
const version = explicit ?? (bump ? await bumpedVersion(bump) : undefined)
if (!version) throw new Error("Pass a version (1.0.2) or --bump=patch|minor|major")
if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`Invalid version '${version}'; expected x.y.z`)
const tag = `omnimodal-v${version}`

process.env.OPENCODE_VERSION = version
if (!process.argv.includes("--skip-build")) await $`bun ./script/build-omnimodal.ts`.cwd(desktop)

const dist = path.join(desktop, "dist-omnimodal")
const assets = ["opencode-desktop-omnimodal-win-x64.exe", "opencode-desktop-omnimodal-win-x64.tar.zst"].map((name) =>
  path.join(dist, name),
)

// Legacy Electron (<=1.15) clients update through electron-updater's GitHub feed, which
// reads latest.yml from the newest release; the Rune installer accepts electron-updater's
// --updated flag, so point that manifest at the setup exe. Rune clients ignore it.
const exe = assets[0]!
const digest = Buffer.from(await crypto.subtle.digest("SHA-512", await Bun.file(exe).arrayBuffer())).toString("base64")
const manifest = path.join(dist, "latest.yml")
await Bun.write(
  manifest,
  `version: ${version}\nfiles:\n  - url: opencode-desktop-omnimodal-win-x64.exe\n    sha512: ${digest}\n    size: ${Bun.file(exe).size}\npath: opencode-desktop-omnimodal-win-x64.exe\nsha512: ${digest}\nreleaseDate: '${new Date().toISOString()}'\n`,
)
assets.push(manifest)
for (const asset of assets) if (!(await Bun.file(asset).exists())) throw new Error(`Missing built asset ${asset}`)

const token = await githubToken()
if (!token) throw new Error("No GitHub token available (set GH_TOKEN or configure git credentials)")

const existing = await fetch(`https://api.github.com/repos/${REPO}/releases/tags/${encodeURIComponent(tag)}`, {
  headers: headers(token),
})
const releaseId = existing.ok
  ? // SAFETY: the 200 response body is GitHub's release object; only its id is read.
    ((await existing.json()) as { id: number }).id
  : await createRelease(token)

for (const asset of assets) await uploadAsset(token, releaseId, asset)
await publishFeedManifest()

console.log(`\nReleased ${tag}: https://github.com/${REPO}/releases/tag/${tag}`)

// Publishes the Rune ReleaseV1 manifest the fork builds poll for updates:
// {service}/opencode/desktop-rune/dev.json on the gh-pages branch (raw.githubusercontent
// serves it). Targets are absolute GitHub release asset URLs; the tar.zst payload is
// installed in place by rune-update after SHA-256 verification against this manifest.
async function publishFeedManifest() {
  const tarName = "opencode-desktop-omnimodal-win-x64.tar.zst"
  const tar = path.join(dist, tarName)
  const sha256 = Buffer.from(await crypto.subtle.digest("SHA-256", await Bun.file(tar).arrayBuffer())).toString("hex")
  const target = {
    url: `https://github.com/${REPO}/releases/download/${tag}/${tarName}`,
    size: Bun.file(tar).size,
    sha256,
  }
  const manifest = {
    schema: 1,
    app: "opencode",
    artifact: "desktop-rune",
    channel: "dev",
    sequence: Math.floor(Date.now() / 1000),
    release: {
      version,
      rollout_percent: 100,
      required: false,
      targets: { "windows-x64-zst": target, "windows-x64": target },
    },
  }
  const relative = "releases/opencode/desktop-rune/dev.json"
  const scratch = path.join(dist, "feed-worktree")
  const exists = await $`git rev-parse --verify "gh-pages^{commit}"`
    .text()
    .then(() => true)
    .catch(() => false)
  await $`git worktree remove --force ${scratch}`.quiet().nothrow()
  if (exists) await $`git worktree add ${scratch} gh-pages`.quiet()
  else await $`git worktree add --orphan -b gh-pages ${scratch}`.quiet()
  try {
    const file = path.join(scratch, relative)
    await Bun.write(file, `${JSON.stringify(manifest, null, 2)}\n`)
    await $`git -C ${scratch} add ${relative}`.quiet()
    const dirty = await $`git -C ${scratch} status --porcelain`.text().then((out) => out.trim() !== "")
    if (dirty) {
      await $`git -C ${scratch} commit -m ${`feed manifest for ${tag}`}`.quiet()
      await $`git -C ${scratch} push origin gh-pages`.quiet()
      console.log(`feed: ${relative} on gh-pages`)
    }
  } finally {
    await $`git worktree remove --force ${scratch}`.quiet().nothrow()
  }
}

async function createRelease(token: string) {
  const head = await $`git rev-parse HEAD`.text().then((out) => out.trim())
  const response = await fetch(`https://api.github.com/repos/${REPO}/releases`, {
    method: "POST",
    headers: headers(token),
    body: JSON.stringify({
      tag_name: tag,
      target_commitish: head,
      name: `OpenCode Omnimodal v${version}`,
      body: await releaseNotes(),
      draft: false,
      prerelease: false,
    }),
  })

  if (!response.ok) throw new Error(`Failed to create release: ${response.status} ${await response.text()}`)

  // SAFETY: the 201 response body is GitHub's release object; createRelease only reads its id.
  return (await response.json()) as { id: number }
}

async function uploadAsset(token: string, releaseId: number, file: string) {
  const name = path.basename(file)
  console.log(`upload: ${name}`)
  // Re-runs replace same-named assets (respins of the same version).
  const existing = await fetch(`https://api.github.com/repos/${REPO}/releases/${releaseId}/assets`, {
    headers: headers(token),
  })
  if (existing.ok) {
    // SAFETY: the 200 response body is GitHub's asset list; only id/name are read.
    const list = (await existing.json()) as Array<{ id: number; name: string }>
    for (const asset of list) {
      if (asset.name !== name) continue
      const deleted = await fetch(`https://api.github.com/repos/${REPO}/releases/assets/${asset.id}`, {
        method: "DELETE",
        headers: headers(token),
      })
      if (!deleted.ok) throw new Error(`Failed to delete stale asset ${name}: ${deleted.status}`)
    }
  }
  const response = await fetch(
    `https://uploads.github.com/repos/${REPO}/releases/${releaseId}/assets?name=${encodeURIComponent(name)}`,
    {
      method: "POST",
      headers: { ...headers(token), "Content-Type": "application/octet-stream" },
      body: Bun.file(file),
    },
  )
  if (!response.ok) throw new Error(`Failed to upload ${name}: ${response.status} ${await response.text()}`)
}

function headers(token: string) {
  return {
    Authorization: `Bearer ${token}`,
    Accept: "application/vnd.github+json",
    "X-GitHub-Api-Version": "2022-11-28",
    "User-Agent": "opencode-omnimodal-release",
  }
}

async function githubToken() {
  const fromEnv = Bun.env.GH_TOKEN ?? Bun.env.GITHUB_TOKEN
  if (fromEnv) return fromEnv
  const proc = Bun.spawn(["git", "credential", "fill"], { stdin: "pipe", stdout: "pipe" })
  proc.stdin.write("protocol=https\nhost=github.com\n\n")
  proc.stdin.end()
  const out = await new Response(proc.stdout).text()
  await proc.exited
  return out
    .split("\n")
    .find((line) => line.startsWith("password="))
    ?.slice("password=".length)
}

async function bumpedVersion(kind: string) {
  const latest = await $`git tag --list "omnimodal-v*" --sort=-version:refname`
    .text()
    .then((out) => out.split("\n")[0]?.trim())
  if (!latest) throw new Error("No omnimodal-v* tags yet; pass an explicit version for the first release")
  const [major = 0, minor = 0, patch = 0] = latest.slice("omnimodal-v".length).split(".").map(Number)
  if (kind === "major") return `${major + 1}.0.0`
  if (kind === "minor") return `${major}.${minor + 1}.0`
  return `${major}.${minor}.${patch + 1}`
}

async function releaseNotes() {
  const base = await $`git tag --list "omnimodal-v*" --sort=-version:refname`
    .text()
    .then((out) => out.split("\n")[0]?.trim())
  const upstream = await $`git describe --tags --abbrev=0 --match="v2.*" HEAD`
    .text()
    .then((out) => out.trim())
    .catch(() => "unknown")
  const full = await $`git log --oneline --no-merges ${base ? `${base}..HEAD` : "-15"}`.text()
  const lines = full.trim().split("\n")
  const log = [...lines.slice(0, 80), ...(lines.length > 80 ? [`…and ${lines.length - 80} more upstream commits`] : [])].join("\n")
  return `Personal OpenCode fork with omnimodal file ingestion: audio, video, and document attachments (OpenRouter \`file\` inputs) via drag-and-drop, paste, \`@\` mentions, and agent Reads. The media conversion, per-chat API key, and per-chat conversion overrides ride in the bundled CLI service.

Built on upstream OpenCode ${upstream} (now the native Rune desktop). Updates come from this repository's releases (no official feed); the legacy Electron build installed side-by-side is no longer updated in place — uninstall it after migrating if you no longer need it.

\`\`\`
${log}
\`\`\`
`
}
