import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {openLegacyWasm} from './legacy.mjs';

const bytes = await readFile(process.argv[2]);
const newLearner = await openLegacyWasm(bytes);
const module = await WebAssembly.compile(bytes);
const reused = await openLegacyWasm(module);
const learner = newLearner();
const peer = reused();
const ok = {status: 'ok'};
const withheld = {status: 'withheld'};
const refused = {status: 'refused'};
const unavailable = {status: 'unavailable'};

assert.ok(learner.stateBytes > 0);
assert.equal(learner.stateBytes, peer.stateBytes);
assert.deepEqual(learner.profile(), unavailable);
assert.deepEqual(learner.rank(1), unavailable);
assert.deepEqual(learner.predict(0), withheld);
assert.deepEqual(learner.observe(0, 1), ok);
assert.deepEqual(learner.predict(0), {status: 'known', value: 1});
assert.deepEqual(learner.predict(1), withheld);
assert.deepEqual(learner.observe(0, 0), refused);
assert.deepEqual(learner.predict(0), {status: 'known', value: 1});
assert.deepEqual(peer.predict(0), withheld);
assert.deepEqual(learner.restore(), refused);
assert.equal(learner.reset(), undefined);
assert.deepEqual(learner.restore(), ok);
assert.deepEqual(learner.predict(0), withheld);

// Alternating settings are the single lowest input bit over all 128 rows.
const lesson = Array(4).fill(0xaaaaaaaa);
assert.deepEqual(learner.learn(0, 0, 0, 0), refused);
for (let i = 0; i < 9; i++) {
  assert.deepEqual(learner.learn(...lesson), {status: 'ok', orderMask: 2});
}
assert.deepEqual(learner.profile(), {status: 'ok', wire: '01070902'});
assert.deepEqual(learner.learn(...lesson), refused);
assert.deepEqual(peer.load('01070902', 1), refused);
assert.deepEqual(peer.load('01070902', 0), ok);
assert.deepEqual(peer.profile(), unavailable);
assert.deepEqual(peer.rank(0), {status: 'ok', value: 0});
assert.deepEqual(peer.load('01070906', 1), ok);
assert.deepEqual(peer.load('0107090a', 1), refused);
for (const malformed of ['01070906\n', '0107090A', '01070900', '01070903', '01070980', '02070906', 0x01070906]) {
  assert.throws(() => peer.load(malformed, 0), TypeError);
}
assert.throws(() => peer.load('01070902', '1'), RangeError);
assert.throws(() => peer.predict(128), RangeError);
assert.throws(() => peer.predict(-1), RangeError);
assert.throws(() => peer.observe(1.2, 0), RangeError);
assert.throws(() => peer.observe('1', 0), RangeError);
assert.throws(() => peer.observe(1, 2), RangeError);
assert.throws(() => peer.observe(1), TypeError);
assert.throws(() => peer.predict(1, 2), TypeError);
assert.throws(() => peer.learn(0x100000000, 0, 0, 0), RangeError);
assert.throws(() => peer.learn(0n, 0, 0, 0), RangeError);
assert.deepEqual(peer.predict(1), withheld);

const header = [0, 97, 115, 109, 1, 0, 0, 0];
const empty = new WebAssembly.Module(Uint8Array.from(header));
const importSection = [2, 8, 1, 1, 97, 1, 98, 2, 0, 1]; // One imported memory.
const imported = new WebAssembly.Module(Uint8Array.from([...header, ...importSection]));
await assert.rejects(openLegacyWasm(empty), /no imports/);
await assert.rejects(openLegacyWasm(imported), /no imports/);
assert.deepEqual(newLearner().predict(0), withheld);
console.log('Legacy Wasm host checks passed');
