# What crosses between learners

Imagine a light that flips when one switch is on, and flips again when two other switches are both on. Two flips cancel. Knowing that pairs matter leaves many possible ways to wire the switches. Which observations would let a second learner identify the wiring?

## A small example you can change

Run `python3 -B examples/transfer.py target/release/soul` from the root after the [native build](../README.md). The script is short enough to read alongside the result. Every learner runs the same native executable. A host supplies synthetic examples and checks answers.

1. Give the donor nine complete examples with individual and pair effects. Its four-byte profile is `01 07 09 06`. Another learner receives nine examples of individual and triple effects and exports `01 07 09 0a`.
2. Test a different wiring on all 29 settings with at most two switches on. These include the all-off setting, seven single-switch settings and 21 pairs. Keep the 99 remaining settings hidden.
3. The original recipient cannot explain these observations with its own family. After importing the donor profile and seeing precisely the same observations it predicts all 99 hidden settings correctly. Remove the import, replay the observations and all 99 are withheld again.

The selected observations deliberately allow a transparent calculation. The all-off output fixes the constant. Toggling one switch reveals its individual contribution. For each pair, cancel those known contributions from the pair's output. The remaining bit is its interaction. These 29 bits determine every output **if this family applies**. As an exercise, add a three-way effect to the target in a disposable copy of the example. It is invisible on the 29 settings and changes answers outside them. The script should report the mismatch.

## How the learner works

The learner is given seven coordinates, the Boolean polynomial language and exact arithmetic over two elements. A complete lesson has 128 truth values. A subset transform recovers the coefficient of each switch product. Applying the transform again must reconstruct the input. Training keeps the count of valid lessons and a bit mask of product sizes that occurred. The constant is always free. No variable positions, coefficient lists, individual answers or per-lesson masks are present in the exported profile.

After nine complete lessons the learner selects its own profile. `import` replaces the active family while preserving the original history. `union` keeps a second family with a separate set of equations. A cold learner allows every order. Each distinct observation adds a linear constraint inside every possible family. The learner reports a value only if all fits in every surviving family agree. If none survive, every output is withheld. A wrong family can also remain consistent and confidently predict an incorrect value.

Use `reset` to clear target evidence while retaining the selection. Use `restore` before the next observation to return to the original profile. Restoration requires replaying the observations to reconstruct earlier predictions. Discard the instance to remove its training history.

The [profile schema](../contracts/interaction-profile-1.schema.json) has exactly 63 admissible values. A single effect of any supported order and a lesson containing every effect of that order can produce identical masks. [The Rust tests](../core/tests/transfer_contract.rs) construct two disjoint nine-lesson histories for every mask. This demonstrates collisions. It provides no confidentiality guarantee. The mask deliberately communicates the hypothesis family and a recipient can exploit that information.

## What was measured separately

The companion [protocol](COMPANION.md) selected a matched donor before generating fresh wiring and sampled **64 random, distinct settings**. The learner saw those settings and their labels. The evaluator held the other 64, checked every prediction and counted a panel as solved only when every hidden answer was correct. It recorded errors and missing predictions separately.

| Primary method | Complete panels out of 256 | Correct hidden bits | Wrong | Withheld |
| --- | ---: | ---: | ---: | ---: |
| Imported recipient, donor or clean recipient, each | 255 | 16,368 | 0 | 16 |
| Original, unrelated or cold, each | 0 | 0 | 0 | 16,384 |
| Conventional method given both candidate families | 255 | 16,368 | 0 | 16 |
| Minimum consistent degree from target alone | 149 | 12,950 | 0 | 3,434 |

[Recorded results](COMPANION.md) cover two batches in both directions. The original and restored predictions matched. Conventional interpolation with the same profile and conventional fitting from the donor's tables matched the imported result. The evidence supports a benefit of an externally selected, relevant restriction. It establishes neither autonomous choice of the prior nor a unique computational advantage.

**When transfer fails.** In eight reversed-family challenges the original solved eight and the imported learner solved zero. In eight further challenges one hidden light was changed without changing any observed light. The imported learner produced eight wrong bits and solved zero complete panels. These adverse cases stay outside the primary 256.

**With less evidence.** A [follow-up study](COMPANION.md) was designed after the 64-observation result and registered before its own draw. Given 32 observations and 96 hidden settings, import solved 95/256 panels against 32/256 for the ordinary solver given both possible families. All 63 gains came from pair-effect panels. Neither method solved a triple-effect panel at that budget. The ordinary solver supplied with the same matched profile solved 95/256. Keep these 256 panels separate from the original study.

The [research verifier](COMPANION.md) owns checks on the study's `transfer-receipt/1` evidence. The [offline demo](COMPANION.md) is an optional companion. The native teaching script, the browser experience and the prospective study have separate purposes. Running the examples again adds no independent trials.
