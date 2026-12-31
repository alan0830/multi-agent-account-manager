import { chmodSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync, copyFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { join, resolve } from "node:path";

const SING_BOX_VERSION = "1.12.24";
const TARGET_ASSETS = {
  "aarch64-apple-darwin": {
    archive: `sing-box-${SING_BOX_VERSION}-darwin-arm64.tar.gz`,
    binName: "sing-box",
    outName: "sing-box-aarch64-apple-darwin",
    archiveSha256: "74327e8cf7a78c584857a2214d0cfb4b0f29abcde8a063730723236117911b41",
    binarySha256: "37bc855ecf20b5d81ff4ba4767528107776c424893594f7db548eaac4c5163f3",
    isZip: false,
  },
  "x86_64-apple-darwin": {
    archive: `sing-box-${SING_BOX_VERSION}-darwin-amd64.tar.gz`,
    binName: "sing-box",
    outName: "sing-box-x86_64-apple-darwin",
    archiveSha256: "df1a1df094aef7783405b31c2c10c375433bc7fef367d2e1836c18c9d81965e7",
    binarySha256: "d190d7b502ee1e8c79fda4b999dfeb34d0c4f8f8d457c2c2a6b4c5ee5280bb36",
    isZip: false,
  },
  "x86_64-pc-windows-msvc": {
    archive: `sing-box-${SING_BOX_VERSION}-windows-amd64.zip`,
    binName: "sing-box.exe",
    outName: "sing-box-x86_64-pc-windows-msvc.exe",
    // Archive digest is published with the official v1.12.24 GitHub asset.
    // Binary digest pins the extracted EXE and validates any cached copy.
    archiveSha256: "41b9cc397ca6a0b364b3ac7abb6ce4fcc2fd925fde11b99e68441176a7014d0a",
    binarySha256: "262572a38006974ad65f65fd94f38cb2c7fb5ebce1f01a9fe09f1a704e561dcc",
    isZip: true,
  },
  "x86_64-unknown-linux-gnu": {
    archive: `sing-box-${SING_BOX_VERSION}-linux-amd64.tar.gz`,
    binName: "sing-box",
    outName: "sing-box-x86_64-unknown-linux-gnu",
    archiveSha256: "447d64c223808420e8ed2778d486239d374eb8d64d8e7d30c8fc536566be74b5",
    binarySha256: "a1106785cfe13f1fdc204fb5797aeb8f0529c918cf8fb269068d2675d500f876",
    isZip: false,
  },
  "aarch64-unknown-linux-gnu": {
    archive: `sing-box-${SING_BOX_VERSION}-linux-arm64.tar.gz`,
    binName: "sing-box",
    outName: "sing-box-aarch64-unknown-linux-gnu",
    archiveSha256: "4be69d5e40e554d3e2034280a9babe4bb87eedd27f34118ad16adad4faaf3f1b",
    binarySha256: "6b15671f900d3a2798cca6c1a6312bb8bbfc3484ce70214dbb44fb4c5f809727",
    isZip: false,
  },
};

function defaultHostTargets() {
  if (process.platform === "darwin") {
    return process.arch === "arm64" ? ["aarch64-apple-darwin"] : ["x86_64-apple-darwin"];
  }
  if (process.platform === "win32") {
    return ["x86_64-pc-windows-msvc"];
  }
  if (process.platform === "linux") {
    return process.arch === "arm64"
      ? ["aarch64-unknown-linux-gnu"]
      : ["x86_64-unknown-linux-gnu"];
  }
  return [];
}

function parseTargetsArg(argv) {
  const idx = argv.indexOf("--targets");
  if (idx >= 0 && argv[idx + 1]) {
    return argv[idx + 1]
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
  }
  return defaultHostTargets();
}

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

async function fetchBinaryForTarget(target, binDir) {
  const spec = TARGET_ASSETS[target];
  if (!spec) {
    throw new Error(`Unsupported sing-box target triple: ${target}`);
  }
  if (!/^[a-f0-9]{64}$/.test(spec.archiveSha256) || !/^[a-f0-9]{64}$/.test(spec.binarySha256)) {
    throw new Error(`Missing required sing-box SHA-256 pin: ${target}`);
  }
  const destPath = join(binDir, spec.outName);
  const stampPath = join(binDir, `.sing-box-version-${target}`);
  const stampedVersion = existsSync(stampPath) ? readFileSync(stampPath, "utf8").trim() : "";
  if (
    existsSync(destPath) &&
    statSync(destPath).size > 1024 * 1024 &&
    stampedVersion === SING_BOX_VERSION &&
    sha256(readFileSync(destPath)) === spec.binarySha256
  ) {
    console.log(`[sing-box] already present (v${SING_BOX_VERSION}): ${destPath}`);
    return;
  }

  const url = `https://github.com/SagerNet/sing-box/releases/download/v${SING_BOX_VERSION}/${spec.archive}`;
  console.log(`[sing-box] downloading ${url}`);
  const resp = await fetch(url, { redirect: "follow" });
  if (!resp.ok) {
    throw new Error(`Failed to download ${url}: HTTP ${resp.status}`);
  }
  const bytes = Buffer.from(await resp.arrayBuffer());
  if (sha256(bytes) !== spec.archiveSha256) {
    throw new Error(`sing-box ${target} archive SHA-256 mismatch; refusing to package it.`);
  }
  const tmpDir = join(binDir, `.tmp-${target}`);
  rmSync(tmpDir, { recursive: true, force: true });
  mkdirSync(tmpDir, { recursive: true });

  const archivePath = join(tmpDir, spec.archive);
  writeFileSync(archivePath, bytes);

  try {
    if (spec.isZip) {
      if (process.platform === "win32") {
        try {
          execFileSync("tar", ["-xf", archivePath, "-C", tmpDir], { stdio: "inherit" });
        } catch {
          execFileSync(
            "powershell",
            [
              "-NoProfile",
              "-Command",
              `Add-Type -AssemblyName System.IO.Compression.FileSystem; [System.IO.Compression.ZipFile]::ExtractToDirectory('${archivePath.replaceAll("'", "''")}', '${tmpDir.replaceAll("'", "''")}')`,
            ],
            { stdio: "inherit" }
          );
        }
      } else {
        execFileSync("unzip", ["-oq", archivePath, "-d", tmpDir], { stdio: "inherit" });
      }
    } else {
      execFileSync("tar", ["-xzf", archivePath, "-C", tmpDir], { stdio: "inherit" });
    }
    const innerFolder = spec.archive.replace(/(\.tar\.gz|\.zip)$/, "");
    const extracted = join(tmpDir, innerFolder, spec.binName);
    if (!existsSync(extracted)) {
      throw new Error(`Expected binary not found in archive: ${extracted}`);
    }
    if (sha256(readFileSync(extracted)) !== spec.binarySha256) {
      throw new Error(`sing-box ${target} binary SHA-256 mismatch; refusing to package it.`);
    }
    const stagingPath = `${destPath}.tmp-${process.pid}`;
    copyFileSync(extracted, stagingPath);
    if (!spec.isZip) {
      chmodSync(stagingPath, 0o755);
    }
    renameSync(stagingPath, destPath);
    writeFileSync(stampPath, `${SING_BOX_VERSION}\n`, "utf8");
    console.log(`[sing-box] ready (v${SING_BOX_VERSION}): ${destPath}`);
  } finally {
    rmSync(tmpDir, { recursive: true, force: true });
  }
}

async function main() {
  const targets = parseTargetsArg(process.argv.slice(2));
  if (targets.length === 0) {
    console.log("[sing-box] no targets to fetch on this platform");
    return;
  }
  const binDir = resolve(process.cwd(), "src-tauri", "binaries");
  mkdirSync(binDir, { recursive: true });
  for (const target of targets) {
    await fetchBinaryForTarget(target, binDir);
  }
  if (process.platform === "darwin") {
    const arm64Bin = join(binDir, "sing-box-aarch64-apple-darwin");
    const x64Bin = join(binDir, "sing-box-x86_64-apple-darwin");
    const arm64Stamp = join(binDir, ".sing-box-version-aarch64-apple-darwin");
    const x64Stamp = join(binDir, ".sing-box-version-x86_64-apple-darwin");
    const universalBin = join(binDir, "sing-box-universal-apple-darwin");
    const arm64Ready =
      existsSync(arm64Bin) &&
      existsSync(arm64Stamp) &&
      readFileSync(arm64Stamp, "utf8").trim() === SING_BOX_VERSION &&
      sha256(readFileSync(arm64Bin)) === TARGET_ASSETS["aarch64-apple-darwin"].binarySha256;
    const x64Ready =
      existsSync(x64Bin) &&
      existsSync(x64Stamp) &&
      readFileSync(x64Stamp, "utf8").trim() === SING_BOX_VERSION &&
      sha256(readFileSync(x64Bin)) === TARGET_ASSETS["x86_64-apple-darwin"].binarySha256;
    if (arm64Ready && x64Ready) {
      const universalTmp = `${universalBin}.tmp-${process.pid}`;
      execFileSync("lipo", ["-create", "-output", universalTmp, arm64Bin, x64Bin], {
        stdio: "inherit",
      });
      chmodSync(universalTmp, 0o755);
      renameSync(universalTmp, universalBin);
      console.log(`[sing-box] ready (v${SING_BOX_VERSION}): ${universalBin}`);
    }
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
