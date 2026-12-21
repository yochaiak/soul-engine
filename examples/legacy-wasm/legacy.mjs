// The scalar surface documented by WebAssembly interface 1.
const arities = new Map([
  ['learn', 4], ['profile', 0], ['load', 2], ['observe', 2], ['predict', 1],
  ['rank', 1], ['reset', 0], ['restore', 0], ['state_bytes', 0],
]);

function withArity(count, operation) {
  return (...args) => {
    if (args.length !== count) throw new TypeError(`Expected ${count} arguments`);
    return operation(...args);
  };
}

function integer(value, limit, name) {
  if (!Number.isInteger(value) || value < 0 || value > limit) {
    throw new RangeError(`${name} must be an integer from 0 to ${limit}`);
  }
  return value;
}

function isOrderMask(mask) {
  return Number.isInteger(mask) && mask >= 2 && mask <= 126 && mask % 2 === 0;
}

function decodeProfile(wire) {
  if (typeof wire !== 'string' || wire.length !== 8 || !/^010709[0-9a-f]{2}$/.test(wire) ||
      !isOrderMask(Number.parseInt(wire.slice(6), 16))) {
    throw new TypeError('Expected a canonical interaction-profile/1 string');
  }
  return Number.parseInt(wire, 16);
}

function unexpected(operation, result) {
  throw new Error(`Unexpected interface 1 ${operation} result ${result}`);
}

function status(operation, result) {
  if (result === 0) return {status: 'ok'};
  if (result === -1) return {status: 'refused'};
  return unexpected(operation, result);
}

/** Load a trusted interface 1 binary with caller-provided bytes or a compiled module. */
export async function openLegacyWasm(source) {
  const module = source instanceof WebAssembly.Module ? source : await WebAssembly.compile(source);
  const imports = WebAssembly.Module.imports(module);
  const exports = WebAssembly.Module.exports(module);
  if (imports.length || exports.length !== arities.size + 1 || !exports.every(({name, kind}) =>
    name === 'memory' ? kind === 'memory' : kind === 'function' && arities.has(name))) {
    throw new TypeError('Expected one memory and the interface 1 functions with no imports');
  }

  // Compilation is shared. Each learner keeps its own Wasm instance and memory.
  return function newLearner() {
    const kernel = new WebAssembly.Instance(module).exports;
    if (!(kernel.memory.buffer instanceof ArrayBuffer) ||
        [...arities].some(([name, count]) => kernel[name].length !== count)) {
      throw new TypeError('Unexpected interface 1 memory or function arity');
    }
    const stateBytes = kernel.state_bytes();
    if (!Number.isInteger(stateBytes) || stateBytes <= 0) unexpected('state_bytes', stateBytes);

    return {
      stateBytes,
      learn: withArity(4, (...words) => {
        const result = kernel.learn(...words.map(word => integer(word, 0xffffffff, 'lesson word')));
        if (result === -1) return {status: 'refused'};
        if (isOrderMask(result)) return {status: 'ok', orderMask: result};
        return unexpected('learn', result);
      }),
      profile: withArity(0, () => {
        const result = kernel.profile();
        if (result === -1) return {status: 'unavailable'};
        if (!Number.isInteger(result) || result < 0 || result > 0xffffffff) unexpected('profile', result);
        const wire = result.toString(16).padStart(8, '0');
        decodeProfile(wire);
        return {status: 'ok', wire};
      }),
      load: withArity(2, (wire, mode) => status('load',
        kernel.load(decodeProfile(wire), integer(mode, 1, 'load mode')))),
      observe: withArity(2, (row, bit) => status('observe',
        kernel.observe(integer(row, 127, 'row'), integer(bit, 1, 'bit')))),
      predict: withArity(1, row => {
        const result = kernel.predict(integer(row, 127, 'row'));
        if (result === 0 || result === 1) return {status: 'known', value: result};
        if (result === 2) return {status: 'withheld'};
        return unexpected('predict', result);
      }),
      rank: withArity(1, index => {
        const result = kernel.rank(integer(index, 0xffffffff, 'survivor index'));
        if (result === -1) return {status: 'unavailable'};
        if (Number.isInteger(result) && result >= 0 && result <= 64) return {status: 'ok', value: result};
        return unexpected('rank', result);
      }),
      reset: withArity(0, () => {
        const result = kernel.reset();
        if (result !== undefined) unexpected('reset', result);
      }),
      restore: withArity(0, () => status('restore', kernel.restore())),
    };
  };
}
