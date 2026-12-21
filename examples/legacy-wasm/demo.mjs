import {readFile} from 'node:fs/promises';
import {openLegacyWasm} from './legacy.mjs';

if (process.argv.length !== 3) {
  console.error('Usage: node examples/legacy-wasm/demo.mjs path/to/soul_wasm.wasm');
  process.exitCode = 2;
} else {
  const newLearner = await openLegacyWasm(await readFile(process.argv[2]));
  const learner = newLearner();
  const accepted = learner.observe(0, 1);
  const known = learner.predict(0);
  const unknown = learner.predict(1);
  const duplicate = learner.observe(0, 0);
  const unchanged = learner.predict(0);
  const peer = newLearner().predict(0);
  if (accepted.status !== 'ok' || known.status !== 'known' || known.value !== 1 ||
      unknown.status !== 'withheld' || duplicate.status !== 'refused' ||
      unchanged.status !== 'known' || unchanged.value !== 1 || peer.status !== 'withheld') {
    throw new Error('Unexpected legacy Wasm demonstration result');
  }
  console.log(`Observed 0 = ${known.value}. Unseen 1 withheld. Duplicate rejected. Fresh peer withheld 0.`);
}
