// SPDX-License-Identifier: AGPL-3.0-only
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtemp, readFile, readdir, rm, writeFile} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

const [rust, wasm] = process.argv.slice(2).map(path => resolve(path));
const driver = fileURLToPath(new URL('./host.mjs', import.meta.url));
const hosts = [[rust], [process.execPath, driver, wasm]];
const expected = '128 fixture predictions 96969696969696969696969696969696';
const refusal = 'Refused generation 2 at floor 2';
const headerBytes = Buffer.byteLength('SOUL-HOST/1');
const wireV1 = '53554c4b010000001e000000000000000a000000000000000b00000000000000';

function invoke([program, ...args], ...command) {
  const result = spawnSync(program, [...args, ...command], {encoding: 'utf8', timeout: 15_000});
  if (result.error) throw result.error;
  assert.equal(result.signal, null);
  return {code: result.status, out: result.stdout.trim(), err: result.stderr.trim()};
}

function success(host, command, store, expectedError = '', ...floor) {
  assert.deepEqual(invoke(host, command, store, ...floor),
    {code: 0, out: expected, err: expectedError});
}

function fails(host, command, store, expectedError, ...floor) {
  assert.deepEqual(invoke(host, command, store, ...floor),
    {code: 1, out: '', err: expectedError});
}

function preview(host, store, activeGeneration, revokedThrough) {
  const receipt = {
    format: 'soul-host-preview/1',
    scope: 30,
    activeGeneration,
    revokedThrough,
    verifiedRows: 128,
    observationsReplayed: 8,
    retainedBytes: 73,
    items: [
      {row: 0, style: 'plain'},
      {row: 5, style: 'plain'},
      {row: 7, style: 'contrast'},
      {row: 57, style: 'contrast'},
      {row: 127, style: 'contrast'},
      {row: 5, style: 'plain'},
    ],
  };
  assert.deepEqual(
    invoke(host, 'preview', store, String(revokedThrough), '0', '5', '7', '57', '127', '5'),
    {code: 0, out: JSON.stringify(receipt), err: ''},
  );
}

async function contents(store) {
  const files = (await readdir(store)).sort();
  return Promise.all(files.map(async name => [name, await readFile(join(store, name))]));
}

async function interruptedWrite(path, prefix) {
  const script = [
    'const fs = require("node:fs");',
    'const file = fs.openSync(process.argv[1], "wx");',
    'fs.writeFileSync(file, Buffer.from(process.argv[2], "hex"));',
    'fs.fsyncSync(file);',
    'process.exit(75);',
  ].join('\n');
  assert.deepEqual(invoke([process.execPath, '-e', script], path, prefix.toString('hex')),
    {code: 75, out: '', err: ''});
}

async function replayPair(root, [writer, replacement], label) {
  const store = join(root, label);
  success(writer, 'start', store);
  const committedPath = join(store, 'committed');
  const stagedPath = join(store, 'staged');
  const legacy = await readFile(committedPath);
  assert.equal(legacy.subarray(-44).toString('hex'), wireV1 + '020000000000000001070902');
  assert.deepEqual(invoke(replacement, 'stage', store), {
    code: 0, out: 'Staged replacement. The committed record is still authoritative.', err: '',
  });
  const pending = await readFile(stagedPath);
  assert.equal(pending.subarray(-44).toString('hex'), wireV1 + '030000000000000001070902');
  const valid = await contents(store);
  for (const host of hosts) {
    success(host, 'read', store);
    preview(host, store, 2, 0);
  }
  assert.deepEqual(await contents(store), valid);

  await rm(stagedPath);
  for (const count of [headerBytes, headerBytes + 2, headerBytes + 18, pending.length - 1]) {
    await interruptedWrite(stagedPath, pending.subarray(0, count));
    const interrupted = await contents(store);
    for (const host of hosts) {
      success(host, 'read', store);
      fails(host, 'recover', store, 'invalid scoped host record version or length');
      assert.deepEqual(await contents(store), interrupted);
    }
    await rm(stagedPath);
  }
  const malformed = Buffer.from(pending);
  malformed[headerBytes + 2] ^= 1;
  await writeFile(stagedPath, malformed, {flag: 'wx'});
  const damaged = await contents(store);
  for (const host of hosts) {
    fails(host, 'recover', store, 'record disagrees with the trusted fixture grant or observations');
    assert.deepEqual(await contents(store), damaged);
  }
  await writeFile(stagedPath, pending);
  success(writer, 'recover', store, refusal);
  assert.deepEqual(await contents(store), [['committed', pending]]);
  for (const host of hosts) {
    success(host, 'read', store, refusal, '2');
    success(host, 'recover', store, refusal, '2');
    preview(host, store, 3, 2);
    fails(host, 'preview', store, 'expected a canonical preview row from 0 to 127', '2', '01');
    fails(host, 'preview', store, 'expected a canonical preview row from 0 to 127', '2', '128');
    fails(host, 'preview', store, 'preview needs between 1 and 128 rows', '2');
    fails(host, 'preview', store, 'preview needs between 1 and 128 rows', '2',
      ...Array(129).fill('0'));
    fails(host, 'stage', store, 'generation was already replaced');
    assert.deepEqual(await contents(store), [['committed', pending]]);
  }

  // The caller's floor is independent of the older restored fixture.
  const olderStore = join(root, label + '-old-snapshot');
  success(writer, 'start', olderStore);
  const older = await contents(olderStore);
  assert.deepEqual(older, [['committed', legacy]]);
  for (const host of hosts) {
    for (const command of ['read', 'recover']) {
      fails(host, command, olderStore, 'committed record predates the trusted revocation floor', '2');
      assert.deepEqual(await contents(olderStore), older);
    }
    fails(host, 'preview', olderStore, 'committed record predates the trusted revocation floor', '2', '0');
    assert.deepEqual(await contents(olderStore), older);
  }
  return [legacy, pending];
}

const temporary = await mkdtemp(join(tmpdir(), 'soul-host-interoperation-'));
try {
  const rustFirst = await replayPair(temporary, hosts, 'rust-start');
  const jsFirst = await replayPair(temporary, [...hosts].reverse(), 'js-start');
  assert.deepEqual(rustFirst, jsFirst);
  console.log('Scoped host recovery and preview passed in both Rust/JS directions, with 128 exact predictions.');
} finally {
  await rm(temporary, {recursive: true, force: true});
}
