import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {openProjectiveSegment} from './segment.mjs';

const module = await WebAssembly.compile(await readFile(process.argv[2]));
const first = await WebAssembly.instantiate(module);
const learner = openProjectiveSegment(first);
const peer = openProjectiveSegment(await WebAssembly.instantiate(module));

const ok = {status: 'ok'};
const value = (numerator, denominator = 1n) => ({...ok, numerator, denominator});
function addStage(instance, observations, expected = ok) {
  for (const i of [2n, 3n, 4n, 5n]) {
    assert.deepEqual(instance.observe([i, 1n], observations(i)), ok);
  }
  assert.deepEqual(instance.appendStage(), expected);
}

assert.deepEqual(learner.at(0), {status: 'no-program'});
assert.deepEqual(learner.appendStage(), {status: 'insufficient'});
assert.deepEqual(learner.observe([1n, 0n], [1n, 1n]), {status: 'invalid-coordinate'});
learner.clearObservations();
addStage(learner, x => [1n, x]);
assert.deepEqual(learner.setGrid([-2n, 1n], [2n, 1n], 5), {...ok, mode: 'certified'});
assert.deepEqual(learner.at(0), value(-1n, 2n));
addStage(learner, x => [1n, x]);
assert.deepEqual(learner.at(0), {status: 'no-such-point'});
assert.deepEqual(learner.setGrid([-2n, 1n], [2n, 1n], 5), {...ok, mode: 'certified'});
assert.deepEqual([0, 1, 2, 3, 4].map(learner.at), [value(-2n), value(-1n),
  {status: 'pole'}, value(1n), value(2n)]);
assert.deepEqual(learner.at(1), value(-1n));
assert.deepEqual(learner.at(2), {status: 'pole'});
assert.equal(first.exports.result_limb(0, 0), 0n);
const changed = [-2n, -1n, 9n, 1n, 2n];
assert.deepEqual(changed.map(x => learner.evaluate([x, 1n])), changed.map(x => value(x)));
assert.deepEqual(learner.at(2), {status: 'pole'});
assert.deepEqual(learner.evaluate([9n, 1n]), value(9n));
assert.deepEqual(learner.evaluate([-6n, 4n]), value(-3n, 2n));
assert.deepEqual(learner.at(5), {status: 'no-such-point'});
assert.deepEqual(learner.setGrid([0n, 1n], [3n, 1n], 3), {status: 'invalid-grid'});
assert.deepEqual(learner.at(0), {status: 'no-such-point'});
assert.throws(() => learner.evaluate([1n << 64n, 1n]), RangeError);
assert.throws(() => learner.at(-1), RangeError);
assert.deepEqual(peer.evaluate([5n, 1n]), {status: 'no-program'});

addStage(peer, x => [x, 1n]);
learner.reset();
assert.deepEqual(peer.evaluate([5n, 1n]), value(5n));
for (let index = 0; index < 3; index++) addStage(learner, x => [x << 20n, 1n]);
const endpoint = (1n << 62n) - 1n;
assert.deepEqual(learner.setGrid([-endpoint, 1n], [endpoint, 1n], 3), {...ok, mode: 'certified'});
assert.deepEqual([0, 1, 2].map(learner.at), [value(-endpoint << 60n), value(0n), value(endpoint << 60n)]);
for (let index = 0; index < 5; index++) addStage(learner, x => [x, 1n]);
assert.deepEqual(learner.setGrid([0n, 1n], [2n, 1n], 3), {...ok, mode: 'certified'});
addStage(learner, x => [x, 1n], {status: 'program-length'});
assert.deepEqual(learner.at(2), value(2n << 60n));

learner.reset();
for (let index = 0; index < 3; index++) addStage(learner, x => [x << 45n, 1n]);
assert.deepEqual(learner.setGrid([0n, 1n], [2n, 1n], 3), {...ok, mode: 'literal'});
assert.deepEqual(learner.at(0), value(0n));
assert.deepEqual(learner.at(1), {status: 'overflow'});
assert.deepEqual(learner.at(2), {status: 'overflow'});
assert.deepEqual(learner.evaluate([0n, 1n]), value(0n));

console.log('WebAssembly segment: held poles, changed input, 128-bit limbs, literal fallback and isolation passed');
