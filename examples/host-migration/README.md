# Offline host migration

The host stores a four-byte Engine profile and ordered observations. Host record version 2 adds the profile format identifier. Both versions retain the original `interaction-profile/1` bytes. Each replay starts fresh Engine processes with the saved profiles and observations. The [fixture](check_migration.py) fixes two synthetic panels with 72 ordered observations and derives 256 expected predictions independently of Engine.

Use Python 3.11 or newer on macOS or Linux. Provide the verified native `soul` commands from [0.1.0 and the candidate release](../../RELEASE.md#repeat-the-010-comparison). From this example directory, run

```sh
python3.11 -IBS check_migration.py /path/to/0.1.0/bin/soul /path/to/candidate/bin/soul
```

The fixture creates its own disposable store. On success it prints the two binary digests, the exact v1 and v2 fixture digests and the checks it ran. Retain the original verified executable, a trusted store directory and an immutable copy of the profile and observation log for an upgrade.

- `python3.11 -IBS host_store.py replay --engine PATH --store DIR` reads `active.json`, the only active record.
- `python3.11 -IBS host_store.py upgrade --engine CANDIDATE --previous-engine PREVIOUS --store DIR` compares both Engine replays, retains the exact legacy bytes, then stages and atomically promotes the new envelope.
- `python3.11 -IBS host_store.py rollback --engine PREVIOUS --store DIR` validates the backup and replays it before promotion. It requires both versions to describe the same records so the example cannot silently discard later work.

The example accepts up to 32 panels with 1 to 64 distinct observations per panel. It assumes a trusted directory, exclusive writer access through the example's file lock and filesystem support for same-directory atomic replacement and syncing. The fixture covers process interruption before promotion, corrupt staged and active envelopes, retry, exact rollback and refusal to discard changed records. If the active record is missing or malformed, the commands stop and leave the available files for operator recovery. Machine power loss, unattended recovery and writers that bypass the example's lock are outside this test.
