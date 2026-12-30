// Set all source/lock file versions together, or fail CI if they have diverged.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { resolve } from "node:path";

const root = fileURLToPath(new URL("../", import.meta.url));
const files = {
  pkg: "package.json",
  npmLock: "package-lock.json",
  tauri: "src-tauri/tauri.conf.json",
  cargo: "src-tauri/Cargo.toml",
  cargoLock: "src-tauri/Cargo.lock",
};
function read(path) { return readFileSync(resolve(root, path), "utf8"); }
function write(path, source) { writeFileSync(resolve(root, path), source, "utf8"); }
const texts = Object.fromEntries(Object.entries(files).map(([key, path]) => [key, read(path)]));
const packagePattern = /^\[package\][\s\S]*?^version = "([^"]+)"$/m;
const cargoLockPattern = /^name = "multi-agent-account-manager"\r?\nversion = "([^"]+)"$/m;
function validVersion(version) {
  return /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)
    && version.split(".").every((part) => Number(part) <= 65535);
}
function collect(source) {
  const lock = JSON.parse(source.npmLock);
  return [
    JSON.parse(source.pkg).version,
    lock.version,
    lock.packages[""].version,
    JSON.parse(source.tauri).version,
    source.cargo.match(packagePattern)?.[1],
    source.cargoLock.match(cargoLockPattern)?.[1],
  ];
}
const current = collect(texts);
const requested = process.argv[2];
if (!requested || requested === "--check") {
  const version = current[0];
  if (!validVersion(version) || !current.every((value) => value === version)) {
    console.error("Inconsistent or invalid version fields:", current);
    process.exit(1);
  }
  console.log(version);
} else {
  if (!validVersion(requested) || process.argv.length !== 3) {
    console.error("Expected MAJOR.MINOR.PATCH, each Windows version component 0..65535.");
    process.exit(1);
  }
  if (current.some((value) => typeof value !== "string")) {
    throw new Error("Cannot safely locate all six version fields.");
  }
  for (const key of ["pkg", "npmLock", "tauri"]) {
    const doc = JSON.parse(texts[key]);
    doc.version = requested;
    if (key === "npmLock") doc.packages[""].version = requested;
    texts[key] = JSON.stringify(doc, null, 2) + "\n";
  }
  texts.cargo = texts.cargo.replace(packagePattern, (match) => match.replace(/^version = "[^"]+"$/m, `version = "${requested}"`));
  texts.cargoLock = texts.cargoLock.replace(cargoLockPattern, (match) => match.replace(/^version = "[^"]+"$/m, `version = "${requested}"`));
  if (!collect(texts).every((value) => value === requested)) throw new Error("Version update failed.");
  for (const [key, path] of Object.entries(files)) write(path, texts[key]);
  console.log(requested);
}
