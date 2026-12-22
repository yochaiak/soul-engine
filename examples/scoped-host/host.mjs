// SPDX-License-Identifier: AGPL-3.0-only
import {mkdir, open, readFile, rename} from 'node:fs/promises';
import {join} from 'node:path';
import {openScopedWasm} from '../scoped-wasm/scoped.mjs';

const header = Buffer.from('SOUL-HOST/1');
const observations = Buffer.from([0, 0, 1, 1, 2, 1, 4, 1, 8, 0, 16, 0, 32, 0, 64, 0]);
const recordBytes = header.length + 2 + observations.length + 44;
const first = 2;
const next = 3;
const scope = 30n;
const source = 10n;
const recipient = 11n;
const verifiedRows = 128;
const usage = 'usage: node host.mjs MODULE {start|stage|read|recover} STORE [MIN_REVOKED_THROUGH]\n'
  + '       node host.mjs MODULE preview STORE MIN_REVOKED_THROUGH ROW [ROW ...]';

function permit(generation) {
  return {scope, source, recipient, generation: BigInt(generation), profile: Uint8Array.of(1, 7, 9, 2)};
}

function checked(action, result) {
  if (result.status !== 'ok') throw new Error(action + ': ' + result.reason);
  return result;
}

function parity(value) {
  let bit = 0;
  for (; value !== 0; value >>>= 1) bit ^= value & 1;
  return bit;
}

function fixture(createLearner, active, revokedThrough) {
  const donor = createLearner({scope, identity: source});
  for (const mask of [1, 2, 4, 8, 16, 32, 64, 3, 5]) {
    let lesson = 0n;
    for (let row = 0; row < 128; row++) lesson |= BigInt(parity(row & mask)) << BigInt(row);
    checked('learn synthetic lesson', donor.learn(BigInt.asUintN(64, lesson), lesson >> 64n));
  }
  const {envelope} = checked('export fixture envelope', donor.exportGrant(permit(active)));
  return {active, revokedThrough, envelope, observations};
}

async function readRecord(path) {
  const file = await open(path, 'r');
  const bytes = Buffer.alloc(recordBytes + 1);
  let length = 0;
  try {
    while (length < bytes.length) {
      const {bytesRead} = await file.read(bytes, length, bytes.length - length, length);
      if (bytesRead === 0) break;
      length += bytesRead;
    }
  } finally {
    await file.close();
  }
  if (length !== recordBytes || !bytes.subarray(0, header.length).equals(header)) {
    throw new Error('invalid scoped host record version or length');
  }
  const [revokedThrough, active] = bytes.subarray(header.length, header.length + 2);
  const end = header.length + 2 + observations.length;
  const saved = bytes.subarray(header.length + 2, end);
  if (!((revokedThrough === 0 && active === first) || (revokedThrough === first && active === next))
      || !saved.equals(observations)) {
    throw new Error('record disagrees with the trusted fixture grant or observations');
  }
  return {revokedThrough, active, observations: saved, envelope: bytes.subarray(end, length)};
}

async function writeNew(path, record) {
  const file = await open(path, 'wx', 0o600);
  try {
    for (const field of [header, Buffer.from([record.revokedThrough, record.active]),
      record.observations, record.envelope]) {
      await file.writeFile(field);
    }
    await file.sync();
  } finally {
    await file.close();
  }
}

function replay(createLearner, record) {
  const {revokedThrough, active, observations: saved, envelope} = record;
  const receiver = createLearner({scope, identity: recipient, generationFloor: BigInt(revokedThrough)});
  if (revokedThrough === first) {
    const stale = receiver.importGrant(permit(first), fixture(createLearner, first, 0).envelope);
    if (stale.status !== 'refused' || stale.reason !== 'stale-generation') {
      throw new Error('expected stale grant refusal');
    }
  }
  checked('import saved envelope', receiver.importGrant(permit(active), envelope));
  for (let index = 0; index < saved.length; index += 2) {
    checked('replay authorized observation', receiver.observe(saved[index], saved[index + 1]));
  }
  let answers = 0n;
  for (let row = 0; row < verifiedRows; row++) {
    const result = receiver.inspect(row);
    if (result.status !== 'conditional' || result.value !== parity(row & 7)) {
      throw new Error('prediction disagrees with fixture at row ' + row);
    }
    answers |= BigInt(result.value) << BigInt(row);
  }
  return {receiver, answers};
}

function show(record, answers) {
  if (record.revokedThrough === first) console.error('Refused generation 2 at floor 2');
  console.log('128 fixture predictions ' + answers.toString(16).padStart(32, '0'));
}

function showPreview(record, answers, rows) {
  console.log(JSON.stringify({
    format: 'soul-host-preview/1',
    scope: Number(scope),
    activeGeneration: record.active,
    revokedThrough: record.revokedThrough,
    verifiedRows,
    observationsReplayed: record.observations.length / 2,
    retainedBytes: recordBytes,
    items: rows.map(row => ({
      row,
      style: ((answers >> BigInt(row)) & 1n) === 0n ? 'plain' : 'contrast',
    })),
  }));
}

function decimalByte(raw, limit, error) {
  if (!/^(0|[1-9][0-9]{0,2})$/.test(raw) || Number(raw) > limit) throw new Error(error);
  return Number(raw);
}

async function run([modulePath, command, store, ...extra]) {
  if (!modulePath || !store || !['start', 'stage', 'read', 'recover', 'preview'].includes(command)) {
    throw new Error(usage);
  }
  let rows;
  if (command === 'preview') {
    if (extra.length === 0) throw new Error(usage);
    const requested = extra.slice(1);
    if (requested.length === 0 || requested.length > verifiedRows) {
      throw new Error('preview needs between 1 and 128 rows');
    }
    rows = requested.map(row => decimalByte(row, verifiedRows - 1, 'expected a canonical preview row from 0 to 127'));
  } else if (extra.length && (extra.length !== 1 || !['read', 'recover'].includes(command))) {
    throw new Error(usage);
  }
  const floor = decimalByte(extra[0] ?? '0', 255, 'invalid trusted revocation floor');
  const createLearner = await openScopedWasm(await WebAssembly.compile(await readFile(modulePath)));
  const committed = join(store, 'committed');
  const staged = join(store, 'staged');
  if (command === 'start') {
    await mkdir(store, {mode: 0o700});
    const record = fixture(createLearner, first, 0);
    const {answers} = replay(createLearner, record);
    await writeNew(committed, record);
    show(record, answers);
    return;
  }

  const current = await readRecord(committed);
  if (current.revokedThrough < floor) {
    throw new Error('committed record predates the trusted revocation floor');
  }
  if (command === 'stage' && current.active !== first) throw new Error('generation was already replaced');
  const {receiver, answers} = replay(createLearner, current);
  if (rows) {
    showPreview(current, answers, rows);
    return;
  }
  if (command === 'stage') {
    const revoked = checked('revoke active generation', receiver.revoke(permit(first)));
    await writeNew(staged, fixture(createLearner, next, Number(revoked.generationFloor)));
    console.log('Staged replacement. The committed record is still authoritative.');
    return;
  }

  if (command === 'recover') {
    const pending = await readRecord(staged).catch(error => {
      if (error.code !== 'ENOENT') throw error;
      return null;
    });
    if (pending) {
      if (current.active !== first || pending.revokedThrough !== current.active) {
        throw new Error('staged record does not replace the committed generation');
      }
      const replacement = replay(createLearner, pending);
      await rename(staged, committed);
      show(pending, replacement.answers);
      return;
    }
  }
  show(current, answers);
}

try {
  await run(process.argv.slice(2));
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
