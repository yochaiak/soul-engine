// Compare the supplied native and Wasm builds against the published 0.1.0
// contract. The historical source archive supplies its public examples.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';

assert.equal(process.argv.length, 7,
  'usage: node check_legacy_compatibility.mjs BASELINE_CLI CANDIDATE_CLI BASELINE_WASM CANDIDATE_WASM BASELINE_ROOT');
const [baselineCli, candidateCli, baselineWasm, candidateWasm, baselineRoot] = process.argv.slice(2).map(path => resolve(path));
const read = path => readFileSync(resolve(baselineRoot, path), 'utf8');
const profiles = JSON.parse(read('contracts/vectors/interaction-profile-1.json'));
assert.equal(profiles.contract, 'interaction-profile/1');

function runCli(path, args, input) {
  const result = spawnSync(path, args, {input, encoding: 'utf8', timeout: 15_000});
  if (result.error) throw result.error;
  assert.equal(result.signal, null);
  return {status: result.status, stdout: result.stdout, stderr: result.stderr};
}

const numeric = [
  ['affine exact', ['affine', '-2', '8'], read('examples/affine.txt'), 'y = (1*x + 5)/3\n-2 -> 1/1\n8 -> 13/3\n'],
  ['polynomial exact', ['discover', '1', '-2'], read('examples/quadratic.txt'), 'degree 2: y = (1*x*x + 0*x + 9)/9\n1 -> 10/9\n-2 -> 13/9\n'],
  ['relation exact', ['relate'], read('examples/keys.tsv'), 'column 1 <-> column 2 on 3 rows (2 candidates checked)\n'],
  ['contradictory observations', ['discover'], read('examples/refusal.txt'), '', 'observation refused: Inconsistent\n'],
  ['incomplete polynomial', ['discover'], '0 1\n1 2\n2 5\n', '', 'no exact relation established: Insufficient\n'],
  ['numeric overflow', ['affine'], '170141183460469231731687303715884105727 1\n', '', 'observation refused: Overflow\n'],
  ['noncanonical numeric', ['affine'], '01 2\n', '', 'expected a canonical signed integer\n'],
  ['noncanonical argument', ['discover', '+1'], '', '', 'expected a canonical signed integer\n'],
  ['ambiguous relation', ['relate'], read('examples/keys.tsv').replace('1\tA2', '2\tA2'), '', 'no unique relation established: Ambiguous\n'],
  ['invalid columns', ['relate'], 'a\tb\n1\n---\na\tb\n', '', 'inconsistent column count\n'],
  ['argument count', ['affine', ...Array.from({length: 9}, (_, i) => String(i))], '', '', 'provide at most eight evaluation arguments\n'],
];
for (const [label, args, input, stdout, stderr = ''] of numeric) {
  const expected = {status: stderr ? 1 : 0, stdout, stderr};
  assert.deepEqual(runCli(baselineCli, args, input), expected, `0.1.0 ${label}`);
  assert.deepEqual(runCli(candidateCli, args, input), expected, `candidate ${label}`);
}

const modules = [baselineWasm, candidateWasm].map(path => new WebAssembly.Module(readFileSync(path)));
const arities = {learn: 4, load: 2, observe: 2, predict: 1, profile: 0, rank: 1, reset: 0, restore: 0, state_bytes: 0};
const exported = Object.keys(arities).concat('memory').sort();
for (const module of modules) {
  assert.deepEqual(WebAssembly.Module.imports(module), []);
  const surface = WebAssembly.Module.exports(module).sort((a, b) => a.name.localeCompare(b.name));
  assert.deepEqual(surface.map(item => item.name).sort(), exported);
  for (const {name, kind} of surface) assert.equal(kind, name === 'memory' ? 'memory' : 'function');
  const first = new WebAssembly.Instance(module).exports;
  const second = new WebAssembly.Instance(module).exports;
  for (const [name, length] of Object.entries(arities)) assert.equal(first[name].length, length, `${name} arity`);
  assert.notEqual(first.memory.buffer, second.memory.buffer, 'instances must own distinct linear memory');
  assert.equal(first.observe(3, 1), 0);
  assert.equal(first.predict(3), 1);
  assert.equal(second.predict(3), 2, 'observation leaked across instances');
}

const cases = Array.from({length: 128}, (_, i) => i);
const weight = value => value.toString(2).replaceAll('0', '').length;
const truth = terms => cases.map(x => terms.reduce((y, term) => y ^ Number((x & term) === term), 0));
const truthWords = rows => Array.from({length: 4}, (_, j) => rows.slice(32 * j, 32 * j + 32)
  .reduce((n, y, i) => n + y * 2 ** i, 0));
const wire = text => Number.parseInt(text, 16);
let wasmComparisons = 0;
let predictionSweeps = 0;
let nativeCommands = 0;
let nativeSessions = 0;
const measured = {};

class Session {
  engines = modules.map(module => new WebAssembly.Instance(module).exports);
  transcript = [];

  both(name, ...args) {
    const [old, next] = this.engines.map(engine => engine[name](...args));
    assert.equal(next, old, `${name}(${args.join(',')})`);
    wasmComparisons++;
    return old;
  }

  check(name, args, expected) {
    assert.equal(this.both(name, ...args), expected, `${name} verification`);
  }

  record(line, expected) { this.transcript.push([line, expected]); }

  profile(expected) {
    this.check('profile', [], expected === 'error' ? -1 : wire(expected));
    this.record('export', expected);
  }

  load(hex, expected, alternative = false) {
    this.check('load', [wire(hex), Number(alternative)], expected);
    this.record(`${alternative ? 'union' : 'import'} ${hex}`, expected === 0 ? 'ok' : 'error');
  }

  observe(x, y, expected = 0) {
    this.check('observe', [x, y], expected);
    this.record(`observe ${x} ${y}`, expected === 0 ? 'ok' : 'error');
  }

  predict(expectedRanks, expectedLabels) {
    const ranks = [this.both('rank', 0), this.both('rank', 1)].filter(rank => rank !== -1);
    assert.equal(this.both('rank', 2), -1);
    const labels = cases.map(x => {
      const value = this.both('predict', x);
      assert.ok([0, 1, 2].includes(value));
      return '01?'[value];
    }).join('');
    if (expectedRanks) assert.deepEqual(ranks, expectedRanks);
    if (expectedLabels) assert.equal(labels, expectedLabels);
    this.record('predict', `${ranks.join(',') || '-'} ${labels}`);
    predictionSweeps++;
    return labels;
  }

  finish() {
    const input = this.transcript.map(([line]) => line).join('\n') + '\n';
    const expected = this.transcript.map(([, reply]) => reply);
    for (const [index, path] of [baselineCli, candidateCli].entries()) {
      const {status, stdout, stderr} = runCli(path, [], input);
      assert.equal(status, 0);
      assert.equal(stderr, '');
      assert.ok(stdout.endsWith('\n'));
      const output = stdout.slice(0, -1).split('\n');
      assert.equal(output.length, expected.length);
      for (const [i, response] of output.entries()) {
        if (expected[i] === null) {
          assert.match(response, /^[1-9][0-9]*$/);
          const name = index === 0 ? 'baseline' : 'candidate';
          const measuredSize = Number(response);
          assert.ok(Number.isSafeInteger(measuredSize));
          measured[`${name}_native_state_bytes`] = measuredSize;
        } else {
          assert.equal(response, expected[i], this.transcript[i][0]);
        }
      }
    }
    nativeSessions++;
    nativeCommands += expected.length;
  }
}

const donor = new Session();
for (const [index, engine] of donor.engines.entries()) {
  const size = engine.state_bytes();
  assert.ok(Number.isSafeInteger(size) && size > 0);
  measured[`${index === 0 ? 'baseline' : 'candidate'}_wasm_state_bytes`] = size;
}
donor.record('size', null); // Layout is reported, outside the interchange contract.
donor.profile('error');
donor.predict([0], '?'.repeat(128));
for (const [i, term] of [3, 5, 6, 9, 10, 12, 17, 18, 20].entries()) {
  const table = truth([64, term]);
  donor.check('learn', truthWords(table), 6);
  donor.record('learn ' + table.join(''), `ok ${i + 1} 6`);
  if (i === 0) {
    donor.profile('error');
    donor.load('01070906', -1);
    donor.check('restore', [], -1);
    donor.record('restore', 'error');
  }
}
donor.profile('01070906');
donor.check('learn', truthWords(truth([1])), -1);
donor.record('learn ' + truth([1]).join(''), 'error');
donor.load('01070906', 0);
donor.observe(3, 1);
const beforeRejectedHandoff = donor.predict([1]);
donor.load('01070902', -1);
assert.equal(donor.predict([1]), beforeRejectedHandoff, 'refusal changed a trained prediction');
donor.profile('01070906');
donor.finish();

const target = new Session();
target.load('01070906', -1, true); // No primary profile yet.
for (const {wire: packet} of profiles.valid) target.load(packet, 0);
for (const packet of profiles.invalidBytes) target.load(packet, -1);
for (const malformed of profiles.invalidText) target.record(`import ${malformed}`, 'error');
target.load('0107090A', 0); // The old CLI accepts uppercase input.
target.load('01070906', 0);
target.profile('error'); // Import never creates own training history.
const labels = truth([0, 16, 33, 66]);
const observed = cases.filter(x => weight(x) <= 2);
for (const x of observed) target.observe(x, labels[x]);
assert.equal(observed.length, 29);
target.predict([29], labels.join(''));
target.observe(0, labels[0], -1); // Duplicate.
target.observe(128, 0, -1);
target.observe(3, 2, -1);
target.check('predict', [128], -1);
target.check('rank', [0xffffffff], -1);
target.check('load', [wire('01070906'), 2], -1);
target.load('01070902', -1); // Selection is locked by observations.
target.check('restore', [], -1);
target.record('restore', 'error');
target.predict([29], labels.join('')); // Refusals preserve the prior result.
target.check('reset', [], undefined);
target.record('reset', 'ok');
target.predict([0], '?'.repeat(128));
target.load('01070902', 0);
target.load('01070902', -1, true); // Same family, redundant.
target.load('01070904', 0, true);
target.load('01070906', -1, true); // Third family exceeds the limit.
target.predict([0, 0], '?'.repeat(128));
for (const [x, y] of [[0, 0], [1, 0], [2, 0], [3, 1]]) target.observe(x, y);
assert.equal(target.predict([2])[3], '1'); // Linear survivor removed; quadratic constraints remain.
target.check('reset', [], undefined);
target.record('reset', 'ok');
target.predict([0, 0], '?'.repeat(128));
target.check('restore', [], 0);
target.record('restore', 'ok');
target.profile('error');
for (const x of cases.slice(0, 64)) target.observe(x, x & 1);
target.observe(64, 0, -1);
target.predict([64], cases.slice(0, 64).map(x => x & 1).join('') + '?'.repeat(64));
target.finish();

console.log(JSON.stringify({
  result: 'pass', baseline: '0.1.0', candidate: 'supplied-artifact',
  native_numeric_cases: numeric.length, native_sessions_per_artifact: nativeSessions,
  native_commands_per_artifact: nativeCommands, wasm_scalar_comparisons: wasmComparisons,
  wasm_imports: [], wasm_exports: exported, wasm_full_prediction_sweeps: predictionSweeps,
  instance_isolation: true, target_low_weight_observations: observed.length,
  target_independently_checked_held_predictions: 128 - observed.length, ...measured,
}));
