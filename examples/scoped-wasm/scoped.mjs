const envelopeBytes = 44;
const maxU64 = (1n << 64n) - 1n;
const operations = [
  'open', 'learn', 'local_profile', 'observe', 'inspect', 'generation_floor', 'reset_current',
  'export_grant', 'exported_chunk', 'import_grant', 'revoke',
];
const reasons = new Map([
  [-1, 'invalid-input'], [-2, 'not-initialized'], [-3, 'already-initialized'],
  [-4, 'invalid-authorization'], [-5, 'unauthorized'], [-6, 'malformed-envelope'],
  [-7, 'profile-mismatch'], [-8, 'stale-generation'], [-9, 'active-transfer'],
  [-10, 'no-active-transfer'], [-11, 'engine-refused'],
]);

function status(code) {
  if (code === 0) return {status: 'ok'};
  const reason = reasons.get(code);
  if (reason) return {status: 'refused', reason};
  throw new Error(`Unexpected scoped Engine status ${code}`);
}

function u64(value, name, min = 0n) {
  if (typeof value !== 'bigint' || value < min || value > maxU64) {
    throw new RangeError(`${name} must be a BigInt from ${min} to ${maxU64}`);
  }
  return value;
}

function smallInteger(value, name, max) {
  if (!Number.isInteger(value) || value < 0 || value > max) {
    throw new RangeError(`${name} must be an integer from 0 to ${max}`);
  }
  return value;
}

function byteView(bytes, length, name) {
  if (!(bytes instanceof Uint8Array) || bytes.byteLength !== length) {
    throw new TypeError(`${name} must be a ${length}-byte Uint8Array`);
  }
  return new DataView(bytes.buffer, bytes.byteOffset, length);
}

function permitArguments({scope, source, recipient, generation, profile}) {
  return [
    u64(scope, 'scope', 1n), u64(source, 'source', 1n), u64(recipient, 'recipient', 1n),
    u64(generation, 'generation', 1n), byteView(profile, 4, 'profile').getUint32(0, true),
  ];
}

/** Open a trusted optional scoped Engine module. Its compiled code is reusable across instances. */
export async function openScopedWasm(source) {
  const module = source instanceof WebAssembly.Module ? source : await WebAssembly.compile(source);
  if (WebAssembly.Module.imports(module).length !== 0) {
    throw new TypeError('Expected a scoped Engine module with no imports');
  }
  return function newLearner({scope, identity, generationFloor = 0n}) {
    const instanceArgs = [u64(scope, 'scope', 1n), u64(identity, 'identity', 1n),
      u64(generationFloor, 'generation floor')];
    const kernel = new WebAssembly.Instance(module).exports;
    if (typeof kernel.abi_version !== 'function' || kernel.abi_version() !== 1 ||
        operations.some(name => typeof kernel[name] !== 'function')) {
      throw new TypeError('Expected scoped Engine interface 1');
    }
    const initialization = status(kernel.open(...instanceArgs));
    if (initialization.status !== 'ok') throw new Error(initialization.reason);
    const floor = () => BigInt.asUintN(64, kernel.generation_floor());

    return {
      learn(low, high) {
        const result = kernel.learn(u64(low, 'low lesson word'), u64(high, 'high lesson word'));
        return result < 0 ? status(result) : {status: 'ok', orderMask: result};
      },
      localProfile() {
        const result = kernel.local_profile();
        if (result < 0) return status(result);
        const bytes = new Uint8Array(4);
        byteView(bytes, 4, 'profile').setUint32(0, result, true);
        return {status: 'ok', bytes};
      },
      observe(row, bit) {
        return status(kernel.observe(smallInteger(row, 'row', 127), smallInteger(bit, 'bit', 1)));
      },
      inspect(row) {
        const packed = kernel.inspect(smallInteger(row, 'row', 127));
        if (packed < 0) return status(packed);
        const result = packed & 3;
        const origin = ['cold', 'local-experience', 'authorized-transfer'][(packed >>> 2) & 3];
        const rank = (packed >>> 16) & 255;
        const report = {
          status: ['conditional', 'conditional', 'underdetermined', 'contradicted-family'][result],
          origin,
          observedInCurrentTask: (packed & 16) !== 0,
          observations: (packed >>> 8) & 255,
          consistentRank: rank === 255 ? null : rank,
        };
        if (result <= 1) report.value = result;
        if (origin === 'authorized-transfer') report.generation = floor();
        return report;
      },
      exportGrant(permit) {
        const result = status(kernel.export_grant(...permitArguments(permit)));
        if (result.status !== 'ok') return result;
        const envelope = new Uint8Array(envelopeBytes);
        const view = byteView(envelope, envelopeBytes, 'envelope');
        for (let index = 0; index < 5; index++) view.setBigUint64(index * 8, kernel.exported_chunk(index), true);
        view.setUint32(40, Number(kernel.exported_chunk(5)), true);
        return {...result, envelope};
      },
      importGrant(permit, envelope) {
        const view = byteView(envelope, envelopeBytes, 'envelope');
        const chunks = Array.from({length: 5}, (_, index) => view.getBigUint64(index * 8, true));
        return status(kernel.import_grant(...permitArguments(permit), ...chunks, view.getUint32(40, true)));
      },
      revoke(permit) {
        const result = status(kernel.revoke(...permitArguments(permit)));
        return result.status === 'ok' ? {...result, generationFloor: floor()} : result;
      },
      generationFloor: floor,
      resetCurrent: () => status(kernel.reset_current()),
    };
  };
}
