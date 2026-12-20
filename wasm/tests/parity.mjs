// Run from a clean offline Engine build. No imports from the research study.
import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {dirname, resolve} from 'node:path'
import {fileURLToPath} from 'node:url'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..')
const target = resolve(process.env.CARGO_TARGET_DIR || resolve(root, 'target'))
const native = resolve(target, 'release', process.platform === 'win32' ? 'soul.exe' : 'soul')
const module = new WebAssembly.Module(readFileSync(process.env.SOUL_WASM || resolve(target, 'wasm32-unknown-unknown/release/soul_wasm.wasm')))
const loadJson = path => JSON.parse(readFileSync(resolve(root, 'contracts', path), 'utf8'))
const schema = loadJson('interaction-profile-1.schema.json')
const vectors = loadJson('vectors/interaction-profile-1.json')
const settings = Array.from({length: 128}, (_, x) => x)
const weight = x => x.toString(2).replaceAll('0', '').length
const bit = x => 1n << BigInt(x)
const hex = n => n.toString(16).padStart(8, '0')
const profile = mask => 0x01070900 | mask
const instance = () => new WebAssembly.Instance(module).exports
let sessions = 0
let commands = 0
let comparisons = 0
let engineBytes

assert.deepEqual(WebAssembly.Module.imports(module), [])
const surface = WebAssembly.Module.exports(module)
assert.deepEqual(surface.filter(k => k.kind === 'memory').map(k => k.name), ['memory'])
assert.deepEqual(surface.filter(k => k.kind !== 'memory').map(k => k.name).sort(),
  ['learn', 'load', 'observe', 'predict', 'profile', 'rank', 'reset', 'restore', 'state_bytes'])
const decode = text => {
  // Never coerce a user-supplied number into an i32 before format validation.
  if (typeof text !== schema.type || text.length < schema.minLength ||
      text.length > schema.maxLength || !new RegExp(schema.pattern).test(text)) return null
  return Number.parseInt(text, 16)
}
for (const bad of [...vectors.invalidText, ...vectors.invalidBytes, ...vectors.noncanonicalJson]) {
  assert.equal(decode(bad), null)
}
for (const {wire, orders} of vectors.valid) {
  assert.equal(decode(wire), profile(orders.reduce((a, k) => a | (1 << k), 0)))
}
for (let i = 0; i < 4; i++) {
  for (let b = 0; b < 256; b++) {
    const bytes = Buffer.from([1, 7, 9, 6])
    bytes[i] = b
    const valid = bytes[0] === 1 && bytes[1] === 7 && bytes[2] === 9 &&
      bytes[3] >= 2 && bytes[3] <= 126 && bytes[3] % 2 === 0
    assert.equal(decode(bytes.toString('hex')) !== null, valid)
  }
}

// Each integer term is a subset of switches. Build tables directly, evaluating
// the products on all 128 settings. The high bit is setting 127.
function lesson(terms) {
  const rows = settings.map(x => terms.reduce((label, term) => label ^ Number((x & term) === term), 0))
  const words = Array.from({length: 4}, (_, i) =>
    rows.slice(i * 32, i * 32 + 32).reduce((word, y, k) => word + y * 2 ** k, 0))
  return {rows, words, mask: terms.reduce((m, t) => t ? m | (1 << weight(t)) : m, 0)}
}

// Independent finite calculation in output space. Each possible monomial is a
// 128-bit truth table. Impose one observation by removing one freely variable
// table and canceling its observed bit from all the other tables. The remaining
// freely variable output bits must be withheld. No production code is called.
const products = settings.map(t => settings.reduce((bits, x) => (x & t) === t ? bits | bit(x) : bits, 0n))
function family(mask, observations) {
  const changes = products.filter((_, t) => !t || (mask & (1 << weight(t))))
  const width = changes.length
  let solution = 0n
  for (const [x, y] of observations) {
    const at = bit(x)
    const pivot = changes.findIndex(t => t & at)
    const different = Number(Boolean(solution & at)) !== y
    if (pivot < 0) {
      if (different) return null
      continue
    }
    const [change] = changes.splice(pivot, 1)
    if (different) solution ^= change
    for (let i = 0; i < changes.length; i++) {
      if (changes[i] & at) changes[i] ^= change
    }
  }
  const free = changes.reduce((a, b) => a | b, 0n)
  const labels = settings.map(x => free & bit(x) ? '?' : solution & bit(x) ? '1' : '0')
  return {rank: width - changes.length, labels}
}
function reference(masks, observations) {
  const valid = masks.map(m => family(m, observations)).filter(Boolean)
  const labels = settings.map(x => {
    const guesses = new Set(valid.map(v => v.labels[x]))
    return guesses.size === 1 ? valid[0].labels[x] : '?'
  }).join('')
  return (valid.map(f => f.rank).join(',') || '-') + ' ' + labels
}

function prediction(wasm) {
  const ranks = [wasm.rank(0), wasm.rank(1)].filter(r => r !== -1)
  assert.equal(wasm.rank(2), -1)
  const labels = settings.map(x => {
    const y = wasm.predict(x)
    assert.ok([0, 1, 2].includes(y))
    return '01?'[y]
  }).join('')
  return (ranks.join(',') || '-') + ' ' + labels
}

// Queue the whole conversation and replay it in a new native process. Each
// expected response has already been checked against the isolated Wasm copy.
class Trial {
  wasm = instance()
  transcript = []
  own = 0
  count = 0
  record(line, response) {
    this.transcript.push([line, response])
  }
  train(terms) {
    const {words, rows, mask} = lesson(terms)
    assert.equal(this.wasm.learn(...words), mask)
    this.own |= mask
    this.record('learn ' + rows.join(''), 'ok ' + (++this.count) + ' ' + this.own)
    assert.equal(this.wasm.profile(), this.count === 9 ? profile(this.own) : -1)
  }
  exported() {
    const p = this.wasm.profile()
    assert.equal(p, this.count === 9 ? profile(this.own) : -1)
    this.record('export', p === -1 ? 'error' : hex(p))
    return p
  }
  load(p, add = 0, status = 0) {
    assert.equal(this.wasm.load(p, add), status)
    this.record((add ? 'union ' : 'import ') + hex(p), status ? 'error' : 'ok')
  }
  restore(status = 0) {
    assert.equal(this.wasm.restore(), status)
    this.record('restore', status ? 'error' : 'ok')
  }
  reset() {
    assert.equal(this.wasm.reset(), undefined)
    this.record('reset', 'ok')
  }
  observe(x, y, status = 0) {
    assert.equal(this.wasm.observe(x, y), status)
    this.record('observe ' + x + ' ' + y, status ? 'error' : 'ok')
  }
  check(masks, observations) {
    const expected = reference(masks, observations)
    assert.equal(prediction(this.wasm), expected)
    this.record('predict', expected)
    comparisons++
    return expected
  }
  finish() {
    const input = this.transcript.map(([line]) => line + '\n').join('')
    const result = spawnSync(native, [], {input, encoding: 'utf8', timeout: 10000})
    if (result.error) throw result.error
    assert.equal(result.status, 0, result.stderr)
    const lines = result.stdout.trimEnd().split(/\r?\n/)
    assert.equal(lines.length, this.transcript.length)
    for (let i = 0; i < lines.length; i++) {
      const [cmd, expected] = this.transcript[i]
      assert.equal(lines[i], expected, 'native mismatch in session ' + sessions + ' at ' + cmd)
    }
    sessions++
    commands += lines.length
  }
}

function checkRefusals() {
  const t = new Trial()
  const w = t.wasm
  assert.ok(w.state_bytes() > 0)
  engineBytes = w.state_bytes()
  assert.equal(w.predict(128), -1)
  assert.equal(w.predict(0xffffffff), -1)
  assert.equal(w.rank(0xffffffff), -1)
  assert.equal(w.load(profile(6), 2), -1)
  t.observe(128, 0, -1)
  t.observe(0, 2, -1)
  t.observe(-1, 1, -1)
  t.load(profile(6), 1, -1)
  t.exported()
  for (const malformed of vectors.invalidText) t.record('import ' + malformed, 'error')
  for (const line of ['learn 0', 'learn ' + '1'.repeat(129), 'learn ' + '0'.repeat(127) + 'x',
    'observe 01 0', 'observe 2 +1', 'import 01070906 junk', 'predict 1', 'restore 1']) {
    t.record(line, 'error')
  }
  for (const terms of vectors.invalidLessons) {
    const {rows, words} = lesson(terms)
    assert.equal(w.learn(...words), -1)
    t.record('learn ' + rows.join(''), 'error')
  }
  t.train([1])
  t.load(profile(10), 0, -1)
  t.restore(-1)
  t.observe(0, 1, -1)
  t.reset()
  for (let i = 2; i <= 9; i++) t.train([i])
  assert.equal(t.exported(), profile(14))
  assert.equal(w.learn(...lesson([1]).words), -1)
  t.record('learn ' + lesson([1]).rows.join(''), 'error')
  for (const text of vectors.invalidBytes) {
    t.load(Number.parseInt(text, 16), 0, -1)
    t.load(Number.parseInt(text, 16), 1, -1)
  }
  t.load(profile(14), 1, -1)
  t.load(profile(2), 1)
  t.load(profile(6), 1, -1)
  t.check([14, 2], [])
  t.load(profile(2))
  // A contradiction disqualifies every remaining hypothesis.
  const contradiction = [[0, 0], [1, 0], [2, 0], [3, 1]]
  for (const [x, y] of contradiction) t.observe(x, y)
  assert.equal(t.check([2], contradiction), '- ' + '?'.repeat(128))
  t.reset()
  t.restore()
  t.check([14], [])
  t.finish()
}

// Fixed engineering examples. No study seed or evidence from a scored run.
const seeds = [0, 1, 42, 1949, 0x13579bdf, 0x80000000, 0xfefefefe, 0xffffffff]
function sample(seed) {
  let state = seed
  return n => {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0
    return Math.floor(n * state / 2 ** 32)
  }
}
function draw(rng, degree) {
  const terms = settings.filter(x => weight(x) === degree)
  const selected = []
  for (let i = 0; i < 3; i++) selected.push(...terms.splice(rng(terms.length), 1))
  selected.push(1 << rng(7))
  if (rng(2)) selected.push(0)
  return selected
}
function exercise(seed, degree) {
  const rng = sample(seed)
  const donor = new Trial(), recipient = new Trial(), wrong = new Trial(), cold = new Trial()
  const copies = [donor, recipient, wrong, cold]
  const buffers = copies.map(t => t.wasm.memory.buffer)
  assert.equal(new Set(buffers).size, copies.length)
  assert.ok(buffers.every(b => b instanceof ArrayBuffer))
  const before = Buffer.from(new Uint8Array(buffers[3]))
  const donorMask = 2 | (1 << degree)
  const originalMask = 2 | (1 << (5 - degree))
  for (const [t, d] of [[donor, degree], [recipient, 5 - degree], [wrong, 4]]) {
    for (let i = 0; i < 9; i++) t.train(draw(rng, d))
  }
  assert.deepEqual(Buffer.from(buffers[3]), before)
  const packet = donor.exported()
  assert.equal(packet, profile(donorMask))
  assert.equal(recipient.exported(), profile(originalMask))
  assert.equal(wrong.exported(), profile(18))
  assert.equal(cold.exported(), -1)
  const truth = lesson(draw(rng, degree)).rows
  const pool = settings.slice()
  const observations = Array.from({length: 64}, () => {
    const [x] = pool.splice(rng(pool.length), 1)
    return [x, truth[x]]
  })
  function solve(t, masks) {
    t.check(masks, [])
    for (const [x, y] of observations) t.observe(x, y)
    const prediction = t.check(masks, observations)
    t.observe(pool[0], truth[pool[0]], -1)
    t.load(packet, 0, -1)
    t.load(profile(18), 1, -1)
    t.restore(-1)
    assert.equal(t.check(masks, observations), prediction)
    return prediction
  }
  const donorAnswer = solve(donor, [donorMask])
  const original = solve(recipient, [originalMask])
  solve(wrong, [18])
  const blank = solve(cold, [254])
  assert.equal(blank.split('?').length - 1, 64)
  recipient.reset()
  recipient.load(packet)
  assert.equal(recipient.exported(), profile(originalMask))
  assert.equal(solve(recipient, [donorMask]), donorAnswer)
  recipient.reset()
  recipient.restore()
  assert.equal(solve(recipient, [originalMask]), original)
  recipient.reset()
  recipient.load(packet, 1)
  solve(recipient, [originalMask, donorMask])
  recipient.reset()
  recipient.check([originalMask, donorMask], [])
  // A fresh recipient can reproduce the donor without any training state.
  cold.reset()
  cold.load(packet)
  assert.equal(solve(cold, [donorMask]), donorAnswer)
  assert.equal(cold.exported(), -1)
  cold.reset()
  cold.restore()
  const [x, y] = observations[0]
  cold.observe(x, y)
  cold.observe(x, 1 - y, -1)
  cold.check([254], [[x, y]])
  assert.equal(prediction(donor.wasm), donorAnswer)
  for (const t of copies) t.finish()
}

checkRefusals()
for (const seed of seeds) for (const degree of [2, 3]) exercise(seed, degree)
console.log(JSON.stringify({
  status: 'pass', engineeringSeeds: seeds.length, directions: 2, nativeProcesses: sessions,
  wasmInstances: sessions, nativeCommands: commands, fullPredictionComparisons: comparisons,
  settingsPerComparison: 128, wasmImports: 0, wasmEngineBytes: engineBytes
}))
