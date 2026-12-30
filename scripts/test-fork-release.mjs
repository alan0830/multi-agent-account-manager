import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));
const runNode = (script, ...args) =>
  execFileSync(process.execPath, [script, ...args], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();

test("fork versions match and can be bumped together without altering the project", () => {
  const dir = mkdtempSync(join(tmpdir(), "maam-version-test-"));
  try {
    mkdirSync(join(dir, "scripts"));
    mkdirSync(join(dir, "src-tauri"));
    const files = ["package.json", "package-lock.json", "src-tauri/Cargo.toml", "src-tauri/Cargo.lock",
      "src-tauri/tauri.conf.json", "scripts/set-fork-version.mjs"];
    for (const file of files) cpSync(join(root, file), join(dir, file));
    const script = join(dir, "scripts/set-fork-version.mjs");
    assert.equal(runNode(script, "--check"), readJson(join(root, "package.json")).version);
    // Git for Windows can check out the TOML files with CRLF line endings.
    for (const file of ["src-tauri/Cargo.toml", "src-tauri/Cargo.lock"]) {
      const path = join(dir, file);
      writeFileSync(path, readFileSync(path, "utf8").replace(/\r?\n/g, "\r\n"));
    }
    assert.equal(runNode(script, "--check"), readJson(join(root, "package.json")).version);
    assert.equal(runNode(script, "12.3.4"), "12.3.4");
    assert.equal(runNode(script, "--check"), "12.3.4");
    assert.match(readFileSync(join(dir, "src-tauri/Cargo.lock"), "utf8"), /name = "multi-agent-account-manager"\r\nversion = "12\.3\.4"/);
    const lock = readJson(join(dir, "package-lock.json"));
    assert.equal(lock.packages[""].version, "12.3.4");
    assert.throws(() => runNode(script, "1.0.0-beta"));
    const pkg = readJson(join(dir, "package.json"));
    pkg.version = "12.3.5";
    writeFileSync(join(dir, "package.json"), JSON.stringify(pkg));
    assert.throws(() => runNode(script, "--check"));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("release manifest points only to Alan's exact tag and verified installer", () => {
  const dir = mkdtempSync(join(tmpdir(), "maam-manifest-test-"));
  try {
    const input = join(dir, "setup.exe");
    const output = join(dir, "assets");
    const bytes = Buffer.from("test fixture (not a real EXE)");
    writeFileSync(input, bytes);
    runNode(join(root, "scripts/prepare-fork-release.mjs"), "12.3.4", input, output);
    const manifest = readJson(join(output, "latest-community.json"));
    const asset = manifest.platforms.windows;
    const filename = "maam-taiwan-community-windows-x64-setup.exe";
    const hash = createHash("sha256").update(bytes).digest("hex");
    assert.equal(manifest.edition, "community");
    assert.equal(manifest.version, "12.3.4");
    assert.deepEqual(Object.keys(manifest.platforms), ["windows"]);
    assert.equal(asset.filename, filename);
    assert.equal(asset.url, `https://github.com/alan0830/multi-agent-account-manager/releases/download/v12.3.4-community/${filename}`);
    assert.equal(asset.sha256, hash);
    assert.equal(asset.size, bytes.length);
    assert.deepEqual(readFileSync(join(output, filename)), bytes);
    assert.equal(readFileSync(join(output, "SHA256SUMS-community.txt"), "utf8"), `${hash}  ${filename}\n`);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
