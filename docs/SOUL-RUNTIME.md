# Numerical source history and exact bounds

## Origin of this source kit

The numerical code comes from the completed Cycle 10 record in the original combined SOUL Engine repository at `c387d534f4f0a83b62f300e61a58a102a7e85a09`. The five Rust sources also matched SOULDEX 0.70.0 at `3a73edaf71a27ade8c4c88463117272cc347bbb1`, under `crates/soul-runtime/src/`. These are historical source identifiers. Neither checkout is required to use the extracted package.

| Original path | Disposition |
| --- | --- |
| `core/src/{affine,affine_keys,polynomial,relations}.rs` | Unchanged under the same relative paths. The affine identifier filter includes Cycle 10's optional second moment. |
| `core/src/lib.rs` | Numerical implementation preserved. The new file additionally declares `pub mod transfer`. |
| `core/src/bin/soul-core.rs` | Moved to [cli/src/numeric.rs](../cli/src/numeric.rs). Its main function became public inside the CLI package for dispatch. The existing arithmetic and key logic is unchanged. |
| `core/{DISCOVERY,RELATIONS,COMPOSITE,TRANSFORMED}.md` | Dated scientific designs moved to this directory. The Cycle 5 reference in `TRANSFORMED.md` is now an archive locator. Their historical application references give context. The [API guide](API.md) describes current behavior. |
| `core/Cargo.toml`, `core/Cargo.lock` | Replaced the nested workspace with one root workspace and local dependencies. The root lockfile covers the library, command and Wasm adapter. The package documentation was updated for this layout. |
| SOULDEX `docs/SOUL-RUNTIME.md` lines 88–122 | The numerical proof below restates the bounded argument so the library can be understood independently of the application. |

[Transfer acquisition and prediction](../core/src/transfer/mod.rs), the native line protocol, Wasm interface and new transfer checks were added for the first release, 0.1.0. The study's [source and build record](COMPANION.md) identifies the inputs used for its native run. The [library tests](../core/tests/transfer_contract.rs) and [parity tests](../wasm/tests/parity.mjs) provide separate engineering checks.

## WEAK contact law

Two equal unit inertias arrive with signed spins `a` and `b`. Write `u = a − b` and `s = |u|`. Transfer `t` has the sign of `u`. The outgoing spins are `a − t` and `b + t`.

| Slip | Transfer magnitude |
| --- | --- |
| 0 ≤ s ≤ 4/3 | 3s/4 |
| 4/3 < s ≤ 12/7 | 2 − 3s/4 |
| 12/7 < s ≤ 2 | s − 1 |
| s > 2 | 1 |

The pieces meet continuously. The magnitude never exceeds the slip or one. Both outputs therefore lie between the inputs, so absolute spins stay at most two for the supported drives. Pair momentum is conserved. The change in rotational energy from incoming to outgoing equals `t(u − t) ≥ 0`.

A drive contacts the first resident, then the second, before its remaining energy is discarded. Summing the contact equations from rest gives `supplied = (first² + second²)/2 + heat + discarded`. This is a mathematical ledger. Physical energy used by a device requires a different measurement.

## Why the integer representation is exact

Let `d = 8` for context drives and `d = 3` for scope. With input denominators dividing `D`, both outputs have denominators dividing `4D`. The threshold `12/7` is tested by integer comparison, so no factor of seven enters the result.

Initially both residents are zero. After event `k−1`, suppose their denominators divide `d·4^(k−1)` and `d·4^k` respectively. The next driver has denominator dividing `d`. The first contact yields spins on the `d·4^k` grid. The second resident is already on that grid. Its contact therefore yields spins on the `d·4^(k+1)` grid. Induction covers all sixteen permitted events.

The internal scale `Q = d·4^17` suffices. Since `Q ≤ 2^37`, scaled spins have magnitude at most `2Q`. At energy scale `2Q²` the total supply is at most `16·(2Q)² = 64Q² ≤ 2^80`. Each nonnegative term is bounded by that supply and the intermediate products fit signed 128-bit integers. Changing the drive alphabet, horizon or contact schedule requires checking the bound again.

## Second-moment extension to transformed keys

For an affine correspondence `q y = p x + b`, extrema determine the slope up to orientation. Reduce `p/q` to coprime integers with positive denominator. Center the right domain at its minimum. Center the left at the corresponding endpoint, using its maximum for reversed orientation. Let `L` and `R` be sums of squared distances from those respective origins.

Exact overlap implies `p² L = q² R`. Coprimality means `L` must divide evenly by `q²` and `R` by `p²`, with equal quotients. Comparing the quotients avoids a potentially oversized product. Without both second moments the earlier endpoint and sum checks remain available. Equal moments can hide different domains. Always require exact full-domain overlap and uniqueness before accepting a correspondence.
