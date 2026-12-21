# Restart a scoped Rust client after staging a replacement

This offline example transfers a synthetic seven-switch profile from a donor to a recipient. The host saves the approved SULK envelope and eight checked observations with a revocation floor. Recovery rebuilds the recipient and verifies all 128 predictions against the fixture. The record holds inputs and authority state. Answers are derived anew on each recovery.

## Run from the Engine source root

Use Rust and Cargo from the local toolchain and a private disposable directory on a local POSIX filesystem. These commands work from an extracted Engine source archive and use the included runtime crate.

```sh
scratch="$(mktemp -d)"
export CARGO_TARGET_DIR="$scratch/target"
cargo build --manifest-path examples/scoped-host/Cargo.toml --locked --offline
client="$scratch/target/debug/soul-scoped-host"

"$client" start "$scratch/store" > "$scratch/before.txt"
"$client" stage "$scratch/store"
"$client" recover "$scratch/store" > "$scratch/after.txt"
cmp "$scratch/before.txt" "$scratch/after.txt"
"$client" recover "$scratch/store" > "$scratch/repeated.txt"
cmp "$scratch/after.txt" "$scratch/repeated.txt"
cat "$scratch/after.txt"
```

The answer line is `128 fixture predictions 96969696969696969696969696969696`. Recovery checks that generation 2 is refused at floor 2 before importing the approved generation 3. When replacing the committed record, the host publishes the floor and envelope in one same-directory replacement. A successful recovery then prints `Refused generation 2 at floor 2` to standard error.

`start` creates a new store and publishes fixture generation 2. `stage` prepares a replacement and exits after writing it. The previous record stays authoritative until `recover` validates the staged generation, restores its observations and replaces the committed record. Another fresh process replays the same committed generation. A malformed staged record stops recovery with a diagnostic and preserves both records for examination.

Run the separate-process fixture with:

```sh
cargo test --manifest-path examples/scoped-host/Cargo.toml --locked --offline
```

The test checks an exit before replacement, refusal of a truncated staged record, byte equality of the committed record during refusal, stale-generation refusal after publication, and exact repeated output in fresh processes.

## Host boundary

The example embeds the trusted fixture grants, profile and observations. The host must establish those independently in a real integration. Each command assumes exclusive access to a trusted local store. Treat staging as preparation and acknowledge revocation only after publishing the replacement. The documented recovery covers a process exit after staging and a malformed stage. Concurrent writers, filesystem rollback and power-loss durability are outside this fixture. For wire fields and authorization semantics, see [Scoped Boolean transfer](../../core/AUTHORIZED-TRANSFER.md).
