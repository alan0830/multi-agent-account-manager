// Produces the release manifest and hash file used by the fork-only updater.
import { createHash } from "node:crypto";
import { createReadStream, copyFileSync, mkdirSync, statSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const [version, source, outDir] = process.argv.slice(2);
if (!version || !source || !outDir || process.argv.length !== 5
    || !/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)
    || !version.split(".").every((part) => Number(part) <= 65535)) {
  throw new Error("Usage: node scripts/prepare-fork-release.mjs <MAJOR.MINOR.PATCH> <setup.exe> <output>");
}
if (process.env.GITHUB_REPOSITORY && process.env.GITHUB_REPOSITORY !== "alan0830/multi-agent-account-manager") {
  throw new Error("This release manifest is specific to Alan's fork.");
}
const repository = "alan0830/multi-agent-account-manager";
const tag = `v${version}-community`;
const filename = "maam-taiwan-community-windows-x64-setup.exe";
const releasePage = `https://github.com/${repository}/releases/tag/${tag}`;
mkdirSync(outDir, { recursive: true });
const exe = resolve(outDir, filename);
copyFileSync(source, exe);
const hash = createHash("sha256");
for await (const chunk of createReadStream(exe)) hash.update(chunk);
const digest = hash.digest("hex");
const manifest = {
  edition: "community",
  version,
  notes: `MAAM Taiwan ${version}（Windows x64）`,
  pub_date: new Date().toISOString(),
  release_page_url: releasePage,
  platforms: {
    windows: {
      url: `https://github.com/${repository}/releases/download/${tag}/${filename}`,
      filename,
      sha256: digest,
      size: statSync(exe).size,
    },
  },
};
writeFileSync(resolve(outDir, "latest-community.json"), JSON.stringify(manifest, null, 2) + "\n");
writeFileSync(resolve(outDir, "SHA256SUMS-community.txt"), `${digest}  ${filename}\n`);
