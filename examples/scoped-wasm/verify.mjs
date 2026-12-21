import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {openScopedWasm} from './scoped.mjs';

const module = await WebAssembly.compile(await readFile(process.argv[2]));
const createLearner = await openScopedWasm(module);
const scope = 0xfedcba9876543210n;
const source = 11n;
const recipient = 22n;
const generation = 0xfffffffffffffff0n;
const lessonWord = 0xaaaaaaaaaaaaaaaan;
const ok = {status: 'ok'};
const refused = reason => ({status: 'refused', reason});
const donor = createLearner({scope, identity: source});
const peer = createLearner({scope, identity: recipient});

assert.throws(() => createLearner({scope: Number(scope), identity: source}), RangeError);
assert.throws(() => createLearner({scope: 1n << 64n, identity: source}), RangeError);
assert.throws(() => peer.learn(-1n, 0n), RangeError);
assert.throws(() => peer.observe(128, 0), RangeError);
assert.throws(() => peer.observe(0, 1.2), RangeError);
assert.equal(donor.localProfile().status, 'refused');
for (let lesson = 0; lesson < 9; lesson++) {
  assert.deepEqual(donor.learn(lessonWord, lessonWord), {status: 'ok', orderMask: 2});
}
const expectedProfile = Uint8Array.of(1, 7, 9, 2);
const profile = donor.localProfile().bytes;
assert.deepEqual(profile, expectedProfile);
const permit = {scope, source, recipient, generation, profile};
assert.deepEqual(donor.observe(0, 0), ok);
assert.deepEqual(donor.exportGrant({...permit, profile: Uint8Array.of(1, 7, 9, 6)}), refused('profile-mismatch'));
assert.deepEqual(peer.exportGrant(permit), refused('unauthorized'));
const {envelope} = donor.exportGrant(permit);
assert.equal(Buffer.from(envelope).toString('hex'),
  '53554c4b010000001032547698badcfe0b000000000000001600000000000000f0ffffffffffffff01070902');

// A byte view starting in the middle of a larger buffer must respect its offset.
const wrapped = new Uint8Array(50);
wrapped.fill(0xff);
wrapped.set(envelope, 3);
assert.throws(() => peer.importGrant(permit, wrapped), TypeError);
const outside = createLearner({scope: scope - 1n, identity: recipient});
assert.deepEqual(outside.importGrant(permit, envelope), refused('unauthorized'));
for (let index = 0; index < envelope.length; index++) {
  const corrupt = envelope.slice();
  corrupt[index] ^= 0x01;
  assert.deepEqual(peer.importGrant(permit, corrupt), refused(index < 8 ? 'malformed-envelope' : 'unauthorized'));
}
assert.equal(peer.generationFloor(), 0n);
assert.equal(peer.inspect(0).origin, 'cold');
assert.deepEqual(peer.importGrant(permit, wrapped.subarray(3, 47)), ok);
assert.deepEqual(peer.inspect(0), {
  status: 'underdetermined', origin: 'authorized-transfer', observedInCurrentTask: false,
  observations: 0, consistentRank: 0, generation,
});
assert.deepEqual(peer.importGrant(permit, envelope), refused('active-transfer'));
assert.equal(outside.inspect(0).origin, 'cold');

for (const row of [0, 1, 2, 4, 8, 16, 32, 64]) assert.deepEqual(peer.observe(row, row & 1), ok);
for (let row = 0; row < 128; row++) {
  const report = peer.inspect(row);
  assert.equal(report.status, 'conditional');
  assert.equal(report.value, row & 1);
  assert.equal(report.generation, generation);
  assert.equal(report.consistentRank, 8);
}
assert.equal(peer.inspect(1).observedInCurrentTask, true);
assert.equal(peer.inspect(127).observedInCurrentTask, false);
assert.deepEqual(peer.revoke({...permit, generation: generation + 1n}), refused('unauthorized'));
assert.equal(peer.inspect(127).value, 1);
assert.deepEqual(peer.observe(127, 0), ok);
assert.equal(peer.inspect(127).status, 'contradicted-family');
assert.equal(peer.inspect(127).consistentRank, null);
assert.deepEqual(peer.resetCurrent(), ok);
assert.equal(peer.inspect(127).status, 'underdetermined');
assert.equal(peer.inspect(127).generation, generation);
assert.deepEqual(peer.revoke(permit), {status: 'ok', generationFloor: generation});
assert.equal(peer.inspect(1).origin, 'cold');
assert.equal(peer.inspect(1).observations, 0);

const reopened = createLearner({scope, identity: recipient, generationFloor: peer.generationFloor()});
assert.deepEqual(reopened.importGrant(permit, envelope), refused('stale-generation'));
const next = {...permit, generation: generation + 1n};
assert.deepEqual(reopened.importGrant(next, donor.exportGrant(next).envelope), ok);
assert.equal(reopened.inspect(0).generation, next.generation);
assert.equal(reopened.inspect(0).status, 'underdetermined');
console.log('Scoped Wasm verified 44 envelope refusals, 128 exact conditional predictions and restart replay');
