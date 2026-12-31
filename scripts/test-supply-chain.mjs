import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, mkdirSync, mkdtempSync, readdirSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
// Git for Windows may check text files out with CRLF. Normalize only line
// endings before structural assertions; the authorization checks are unchanged.
const normalizeText = (source) => source.replace(/\r\n/g, "\n");
const read = (name) => normalizeText(readFileSync(join(root, name), "utf8"));

test("Windows CRLF workflow text preserves the same security assertions as LF", () => {
  const lf = read(".github/workflows/windows-community.yml");
  const crlf = lf.replace(/\n/g, "\r\n");
  assert.equal(normalizeText(crlf), lf);
  const publish = normalizeText(crlf).match(/\n  publish:\n([\s\S]*?)(?:\n  [a-z-]+:\n)/)?.[1];
  assert.ok(publish);
  assert.match(publish, /github\.ref_name != 'alan\/security-validation'/);
  assert.match(publish, /needs: \[windows, smoke, dependency-audit, rust-quality\]/);
});

test("all workflow action references use full immutable commits; upstream repo jobs remain guarded", () => {
  for (const name of readdirSync(join(root, ".github", "workflows")).filter(x => x.endsWith(".yml"))) {
    const source = read(".github/workflows/" + name);
    for (const m of source.matchAll(/^\s*(?:-\s+)?uses:\s+(\S+)/gm)) {
      if (!m[1].startsWith("./")) assert.match(m[1], /^[\w.-]+\/[\w.-]+@[a-f0-9]{40}$/, m[1]);
    }
    if (name !== "windows-community.yml") {
      const jobs = source.split("\njobs:\n")[1];
      assert.ok(jobs, name);
      for (const segment of jobs.split(/\n(?=  [a-zA-Z][\w-]+:\s*\n)/)) {
        if (segment.trim()) assert.match(segment, /github\.repository == 'ldjx7\/multi-agent-account-manager'/, name);
      }
    }
  }
});

test("community Rust toolchain is an exact version aligned with every CI job", () => {
  const toolchain = read("rust-toolchain.toml");
  const channel = toolchain.match(/^channel = "(\d+\.\d+\.\d+)"$/m)?.[1];
  assert.ok(channel, "rustup channel must be an exact release, not stable/nightly");
  assert.match(toolchain, /^profile = "minimal"$/m);
  assert.match(toolchain, /^components = \["rustfmt", "clippy"\]$/m);
  const workflow = read(".github/workflows/windows-community.yml");
  const actionRefs = [...workflow.matchAll(/^\s*- uses: dtolnay\/rust-toolchain@[a-f0-9]{40}[^\n]*$/gm)];
  const versions = [...workflow.matchAll(/^      - uses: dtolnay\/rust-toolchain@[a-f0-9]{40}[^\n]*\n        with:\n          toolchain: "([^"]+)"$/gm)];
  assert.equal(actionRefs.length, 3, "build/validation, dependency-audit and rust-quality");
  assert.equal(versions.length, actionRefs.length, "each Rust setup has an explicit version");
  assert.ok(versions.every((match) => match[1] === channel), "CI must match the repository toolchain");
});

test("validation artifact copies bytes but is not updater-compatible", () => {
  const dir = mkdtempSync(join(tmpdir(), "maam-validation-artifact-"));
  try {
    const source = join(dir, "fixture.exe");
    const out = join(dir, "out");
    const body = Buffer.from("fictional test bytes");
    writeFileSync(source, body);
    const commit = "0123456789012345678901234567890123456789";
    const script = join(root, "scripts", "prepare-validation-artifact.mjs");
    const invoke = (...args) => execFileSync(process.execPath, [script, ...args], {encoding: "utf8", stdio: ["ignore", "pipe", "pipe"]});
    const info = JSON.parse(invoke("1.1.1", commit, source, out));
    assert.equal(info.artifactName, "maam-taiwan-TEST-ONLY-windows-x64-1.1.1-012345678901");
    assert.notEqual(info.installerName, "maam-taiwan-community-windows-x64-setup.exe");
    assert.equal(info.hashName, "SHA256SUMS-validation.txt");
    assert.equal(info.sha256, createHash("sha256").update(body).digest("hex"));
    assert.deepEqual(readFileSync(join(out, info.installerName)), body);
    assert.equal(readFileSync(join(out, info.hashName), "utf8"), `${info.sha256}  ${info.installerName}\n`);
    assert.deepEqual(readdirSync(out).sort(), [info.installerName, info.hashName, "TEST-ONLY.txt"].sort());
    const stale = join(dir, "stale");
    mkdirSync(stale);
    writeFileSync(join(stale, "latest-community.json"), "{}");
    assert.throws(() => invoke("1.1.1", commit, source, stale));
    assert.throws(() => invoke("1.1.1", "not-a-commit", source, join(dir, "bad")));
  } finally { rmSync(dir, {recursive: true, force: true}); }
});

test("validation branch cannot publish; stable publication requires audit, quality and smoke", () => {
  const workflow = read(".github/workflows/windows-community.yml");
  assert.match(workflow, /branches: \[.*"alan\/security-validation"/);
  const publish = workflow.match(/\n  publish:\n([\s\S]*?)(?:\n  [a-z-]+:\n)/)?.[1];
  assert.ok(publish);
  assert.match(publish, /github\.event_name == 'workflow_dispatch'/);
  assert.match(publish, /inputs\.publish_release == true/);
  assert.match(publish, /github\.ref_name == github\.event\.repository\.default_branch/);
  assert.match(publish, /github\.ref_name != 'alan\/security-validation'/);
  assert.match(publish, /needs: \[windows, smoke, dependency-audit, rust-quality\]/);
  assert.match(workflow, /scripts\/prepare-validation-artifact\.mjs/);
  const installerGuard = /if: github\.ref_name != 'alan\/security-validation'/;
  for (const marker of ["Build pure open-source NSIS package", "Prepare installer and digest (test branch has no update manifest)"]) {
    const step = workflow.split(`- name: ${marker}\n`)[1]?.split(/\n      - (?:name|uses):/)[0];
    assert.ok(step, marker);
    assert.match(step, installerGuard, marker);
  }
  const upload = workflow.match(/uses: actions\/upload-artifact@[^\n]+\n([^\n]+)\n\s+with:\n\s+name: \$\{\{ steps\.package\.outputs\.artifact_name \}\}/);
  assert.ok(upload, "candidate installer upload");
  assert.match(upload[1], installerGuard);
  const smoke = workflow.match(/\n  smoke:\n([\s\S]*?)(?:\n  [a-z-]+:\n)/)?.[1];
  assert.ok(smoke);
  assert.match(smoke, /if: github\.repository == 'alan0830\/multi-agent-account-manager' && github\.ref_name != 'alan\/security-validation'/);
  assert.match(workflow, /cargo clippy --locked .* -- -D warnings/);
  assert.match(workflow, /cargo audit --file src-tauri\/Cargo.lock --json/);
});

test("each known sing-box target requires both archive and cached binary SHA-256", () => {
  const script = read("scripts/fetch-sing-box.mjs");
  for (const m of script.matchAll(/"([a-z0-9_-]+-(?:darwin|msvc|gnu))": \{([\s\S]*?)\n  \},/g)) {
    assert.match(m[2], /archiveSha256: "[a-f0-9]{64}"/, m[1]);
    assert.match(m[2], /binarySha256: "[a-f0-9]{64}"/, m[1]);
  }
  assert.equal((script.match(/archiveSha256: "[a-f0-9]{64}"/g) || []).length, 5);
  assert.equal((script.match(/binarySha256: "[a-f0-9]{64}"/g) || []).length, 5);
  assert.match(script, /sha256\(readFileSync\(destPath\)\) === spec\.binarySha256/);
  assert.match(script, /sha256\(bytes\) !== spec\.archiveSha256/);
  assert.match(script, /sha256\(readFileSync\(extracted\)\) !== spec\.binarySha256/);
});

test("both-scope candidate keeps the old current-user default and detects old uninstall records", () => {
  const config = JSON.parse(read("src-tauri/tauri.conf.json"));
  assert.equal(config.bundle.windows.nsis.installMode, "both");
  const nsis = read("src-tauri/nsis/installer.nsi");
  assert.match(nsis, /!define MULTIUSER_INSTALLMODE_DEFAULT_CURRENTUSER\b/);
  assert.match(nsis, /!define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_VALUENAME "DisplayVersion"/);
  assert.match(nsis, /StrCpy \$INSTDIR "\$LOCALAPPDATA\\\$\{INSTALLDIRNAME\}"/);
  assert.match(nsis, /LangString maamDeleteAppData \$\{LANG_TRADCHINESE\} "刪除本機資料（未勾選即保留）"/);
  const workflow = read(".github/workflows/windows-community.yml");
  assert.match(workflow, /install_scope: \[currentUser, allUsers, existing-currentUser\]/);
  const smoke = read("scripts/smoke-windows-installer.ps1");
  assert.match(smoke, /if \(\$PreviousInstaller\) \{ @\('\/S', '\/UPDATE'\) \}/);
  assert.match(smoke, /'no-install-in-other-scope'/);
});
