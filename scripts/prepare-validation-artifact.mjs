// A candidate keeps the existing app version but cannot be mistaken for a
// stable updater asset. Never writes latest-community.json.
import { createHash } from "node:crypto";
import { createReadStream, copyFileSync, existsSync, mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [version, commit, source, output] = process.argv.slice(2);
if (!version || !/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)
    || !version.split(".").every((part) => Number(part) <= 65535)
    || !commit || !/^[a-f0-9]{40}$/.test(commit)
    || !source || !output || process.argv.length !== 6) {
  throw new Error("Usage: node scripts/prepare-validation-artifact.mjs <version> <40-char commit> <setup.exe> <output>");
}
if (process.env.GITHUB_REPOSITORY && process.env.GITHUB_REPOSITORY !== "alan0830/multi-agent-account-manager") {
  throw new Error("Validation package is specific to Alan's fork.");
}
if (existsSync(output) && readdirSync(output).length !== 0) {
  throw new Error("Refusing nonempty artifact directory; stale release manifests are unsafe.");
}
mkdirSync(output, { recursive: true });
const stem = `maam-taiwan-TEST-ONLY-windows-x64-${version}-${commit.slice(0, 12)}`;
const installerName = `${stem}-setup.exe`;
const hashName = "SHA256SUMS-validation.txt";
const target = join(output, installerName);
copyFileSync(source, target);
const hash = createHash("sha256");
for await (const chunk of createReadStream(target)) hash.update(chunk);
const digest = hash.digest("hex");
writeFileSync(join(output, hashName), `${digest}  ${installerName}\n`, "utf8");
writeFileSync(join(output, "TEST-ONLY.txt"),
  `TEST ONLY; not a Release or updater asset.\nCommit=${commit}\nVersion=${version}\nRun=${process.env.GITHUB_RUN_ID ?? "local"}\nInstall only in a disposable test VM.\n`, "utf8");
process.stdout.write(JSON.stringify({ artifactName: stem, installerName, hashName, sha256: digest }));
