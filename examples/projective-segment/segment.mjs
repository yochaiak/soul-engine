const failures = [
  null, 'invalid-coordinate', 'insufficient', 'inconsistent', 'pole', 'overflow',
  'no-program', 'program-length', 'invalid-grid', 'no-such-point',
];

function rational(value) {
  if (!Array.isArray(value) || value.length !== 2) {
    throw new TypeError('Expected a numerator and denominator');
  }
  for (const part of value) {
    if (typeof part !== 'bigint' || BigInt.asIntN(64, part) !== part) {
      throw new RangeError('Current coordinates must be signed 64-bit BigInts');
    }
  }
  return value;
}

function unsignedIndex(value) {
  if (!Number.isInteger(value) || value < 0 || value > 0xffffffff) {
    throw new RangeError('Expected an unsigned 32-bit index or count');
  }
  return value;
}

function checked(code) {
  if (code === 0) return {status: 'ok'};
  if (failures[code]) return {status: failures[code]};
  throw new Error(`Unrecognized segment response ${code}`);
}

/** Attach a client to a separately instantiated projective-segment module. */
export function openProjectiveSegment(instance) {
  const kernel = instance.exports;
  function component(index) {
    const low = BigInt.asUintN(64, kernel.result_limb(index, 0));
    return (kernel.result_limb(index, 1) << 64n) | low;
  }
  function interpret(code) {
    return code === 0
      ? {status: 'ok', numerator: component(0), denominator: component(1)}
      : checked(code);
  }
  return {
    reset: () => kernel.reset(),
    clearObservations: () => kernel.clear_observations(),
    observe: (input, output) => checked(kernel.observe(...rational(input), ...rational(output))),
    appendStage: () => checked(kernel.append_stage()),
    setGrid(first, last, count) {
      const code = kernel.set_grid(...rational(first), ...rational(last), unsignedIndex(count));
      if (code === 0) return {status: 'ok', mode: 'certified'};
      if (code === 10) return {status: 'ok', mode: 'literal'};
      return checked(code);
    },
    at: index => interpret(kernel.evaluate_grid(unsignedIndex(index))),
    evaluate: point => interpret(kernel.evaluate_point(...rational(point))),
  };
}
