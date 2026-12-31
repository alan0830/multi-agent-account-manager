import assert from 'node:assert/strict';
import test from 'node:test';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { selectWindowsLibTestExecutable, runNamedTests } from './windows-lib-tests.mjs';

test('select exact package library test artifact, reject stale and ambiguous executables', (t) => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'maam-ci-test-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const deps = path.join(root, 'target', 'x86_64-pc-windows-msvc', 'debug', 'deps');
  fs.mkdirSync(deps, { recursive: true });
  const manifest = path.join(root, 'Cargo.toml');
  const exe = path.join(deps, 'multi_agent_account_manager_lib-fixture.exe');
  fs.writeFileSync(exe, 'fixture');
  const lib = { name: 'multi_agent_account_manager_lib', kind: ['staticlib', 'cdylib', 'rlib'] };
  const pkg = { name: 'multi-agent-account-manager', id: 'path+file:///fixture#multi-agent-account-manager@1.1.1', manifest_path: manifest, targets: [lib] };
  const metadata = { target_directory: path.join(root, 'target'), packages: [pkg] };
  const artifact = { reason: 'compiler-artifact', package_id: pkg.id, target: lib, profile: { test: true }, executable: exe };
  const finish = { reason: 'build-finished', success: true };
  const irrelevant = [
    { ...artifact, package_id: 'dependency' },
    { ...artifact, profile: { test: false } },
    { ...artifact, target: { ...lib, name: 'multi_agent_account_manager' } },
  ];
  assert.equal(selectWindowsLibTestExecutable(metadata, [...irrelevant, artifact, finish], manifest), exe);
  const buildOut = path.join(root, 'target', 'x86_64-pc-windows-msvc', 'debug', 'build', 'fixture', 'out');
  fs.mkdirSync(buildOut, { recursive: true });
  const alternate = path.join(buildOut, 'multi_agent_account_manager_lib-fixture.exe');
  fs.writeFileSync(alternate, 'fixture');
  assert.equal(selectWindowsLibTestExecutable(metadata, [{ ...artifact, executable: alternate }, finish], manifest), alternate);
  for (const msgs of [[...irrelevant, finish], [artifact, artifact, finish], [artifact], [artifact, { ...finish, success: false }]]) {
    assert.throws(() => selectWindowsLibTestExecutable(metadata, msgs, manifest));
  }
  const stray = path.join(root, 'stray.exe');
  fs.writeFileSync(stray, 'fixture');
  assert.throws(() => selectWindowsLibTestExecutable(metadata, [{ ...artifact, executable: stray }, finish], manifest));
  assert.throws(() => selectWindowsLibTestExecutable(metadata, [{ ...artifact, executable: 'relative.exe' }, finish], manifest));
});

test('each filter is listed before running and zero/failing tests stop the gate', (t) => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'maam-libtest-fixture-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const fixture = path.join(root, 'fake-libtest.cjs');
  const calls = path.join(root, 'calls.jsonl');
  fs.writeFileSync(fixture, `
    const fs = require('fs');
    const [calls, filter, mode] = process.argv.slice(2);
    if (fs.realpathSync(process.cwd()) !== fs.realpathSync(require('path').dirname(calls))) process.exit(2);
    fs.appendFileSync(calls, JSON.stringify([filter, mode]) + '\\n');
    if (mode === '--list') console.log(filter === 'missing' ? '0 tests, 0 benchmarks' : filter + '::fixture: test');
    else if (mode !== '--test-threads=1' || filter === 'failing') process.exit(1);
  `);
  const run = (...filters) => runNamedTests(process.execPath, filters, [fixture, calls], root);
  run('updater::tests', 'local_mcp_security');
  assert.throws(() => run('missing', 'never'), /zero tests/);
  assert.throws(() => run('failing', 'never'), /exited with 1/);
  assert.deepEqual(fs.readFileSync(calls, 'utf8').trim().split('\n').map(JSON.parse), [
    ['updater::tests', '--list'], ['updater::tests', '--test-threads=1'],
    ['local_mcp_security', '--list'], ['local_mcp_security', '--test-threads=1'],
    ['missing', '--list'],
    ['failing', '--list'], ['failing', '--test-threads=1'],
  ]);
});
