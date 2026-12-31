// Compile once and run exact named libtest filters from Cargo's own artifact.
// This is intentionally limited to the Windows community CI test target.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const manifest = 'src-tauri/Cargo.toml';
const target = 'x86_64-pc-windows-msvc';
const packageName = 'multi-agent-account-manager';
const libraryName = 'multi_agent_account_manager_lib';

function execute(executable, args, { capture = false, cwd } = {}) {
  const result = spawnSync(executable, args, {
    encoding: 'utf8',
    cwd,
    stdio: ['ignore', capture ? 'pipe' : 'inherit', 'inherit'],
    // Entire Cargo compiler-artifact NDJSON stream, not arbitrary terminal output.
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    if (capture && result.stdout) process.stdout.write(result.stdout);
    throw new Error(`${executable} exited with ${result.status ?? result.signal}`);
  }
  return result.stdout ?? '';
}

function comparisonPath(file) {
  const absolute = path.resolve(file);
  return process.platform === 'win32' ? absolute.toLowerCase() : absolute;
}

export function selectWindowsLibTestExecutable(metadata, messages, manifestPath) {
  const packages = metadata.packages.filter((pkg) =>
    pkg.name === packageName && comparisonPath(pkg.manifest_path) === comparisonPath(manifestPath));
  if (packages.length !== 1) throw new Error('Expected exactly one workspace package');
  const pkg = packages[0];
  const libraries = pkg.targets.filter((item) =>
    item.name === libraryName && item.kind.some((kind) => ['lib', 'rlib', 'staticlib', 'cdylib'].includes(kind)));
  if (libraries.length !== 1) throw new Error('Expected exact MAAM library target');
  if (!messages.some((m) => m.reason === 'build-finished' && m.success === true)) {
    throw new Error('Cargo did not report a successful build');
  }
  const artifacts = messages.filter((m) =>
    m.reason === 'compiler-artifact' &&
    m.package_id === pkg.id &&
    m.target?.name === libraryName &&
    JSON.stringify(m.target.kind) === JSON.stringify(libraries[0].kind) &&
    m.profile?.test === true &&
    typeof m.executable === 'string');
  if (artifacts.length !== 1) {
    throw new Error(`Expected exactly one MAAM library test executable, found ${artifacts.length}`);
  }
  const executable = artifacts[0].executable;
  if (!path.isAbsolute(executable) || !executable.endsWith('.exe') || /[\r\n\0]/.test(executable)) {
    throw new Error('Invalid Windows test executable path');
  }
  const targetDebug = path.join(metadata.target_directory, target, 'debug');
  const inside = (root, file) => {
    const relative = path.relative(comparisonPath(root), comparisonPath(file));
    return Boolean(relative) && !path.isAbsolute(relative) &&
      relative !== '..' && !relative.startsWith(`..${path.sep}`);
  };
  // Cargo's build directory layout can differ between toolchain versions.
  // Trust only the exact artifact from this invocation within the target's
  // debug directory, not a glob or hard-coded deps subdirectory.
  if (!inside(targetDebug, executable) ||
      !inside(fs.realpathSync(targetDebug), fs.realpathSync(executable)) ||
      !fs.statSync(executable).isFile()) {
    throw new Error('Test executable is not within expected Cargo target directory');
  }
  return executable;
}

export function runNamedTests(executable, filters, prefixArgs = [], cwd) {
  if (!filters.length) throw new Error('At least one test filter is required');
  for (const filter of filters) {
    if (!filter || filter.startsWith('-') || /[\r\n\0]/.test(filter)) throw new Error('Invalid test filter');
    const listing = execute(executable, [...prefixArgs, filter, '--list'], { capture: true, cwd });
    if (!listing.split(/\r?\n/).some((line) => line.endsWith(': test'))) {
      throw new Error(`Regression filter matched zero tests: ${filter}`);
    }
    process.stdout.write(listing);
    execute(executable, [...prefixArgs, filter, '--test-threads=1'], { cwd });
  }
}

function compile() {
  if (!process.env.GITHUB_ENV || process.platform !== 'win32') {
    throw new Error('Compilation is reserved for the Windows CI job');
  }
  const metadata = JSON.parse(execute('cargo', [
    'metadata', '--locked', '--no-deps', '--format-version', '1', '--manifest-path', manifest,
  ], { capture: true }));
  const messages = execute('cargo', [
    'test', '--locked', '--manifest-path', manifest, '--target', target, '--lib', '--no-run', '--message-format=json',
  ], { capture: true }).split(/\r?\n/).filter(Boolean).map((line) => JSON.parse(line));
  for (const message of messages) {
    if (message.reason === 'compiler-message' && message.message?.rendered) {
      process.stderr.write(message.message.rendered);
    }
  }
  const executable = selectWindowsLibTestExecutable(metadata, messages, manifest);
  fs.appendFileSync(process.env.GITHUB_ENV, `MAAM_WINDOWS_LIB_TEST_EXE=${executable}\n`, 'utf8');
  console.log(`Verified MAAM Windows library test executable: ${executable}`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const [operation, ...filters] = process.argv.slice(2);
    if (operation === 'compile' && !filters.length) {
      compile();
    } else if (operation === 'run') {
      const executable = process.env.MAAM_WINDOWS_LIB_TEST_EXE;
      if (process.platform !== 'win32' || !executable || !path.isAbsolute(executable) ||
          !executable.endsWith('.exe') || !fs.statSync(executable).isFile()) {
        throw new Error('Missing verified Windows library test executable');
      }
      // Cargo starts library unit tests in the package manifest directory.
      runNamedTests(executable, filters, [], path.resolve(path.dirname(manifest)));
    } else {
      throw new Error('Use compile or run <test filter>...');
    }
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
