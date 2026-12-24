# Contribute to SOUL Engine

**A clear disagreement is a contribution.** Yochai Akoka maintains SOUL independently. You can challenge a claim, clarify a message or test a boundary without funding the project or writing code. SOUL Research and SOUL Engine are available together. SOULDEX is published in [its own repository](https://github.com/yochaiak/souldex-public).

[Read the project](README.md) · [Review decisions](GOVERNANCE.md) · [Report privately](SECURITY.md) · [Support the work](SUPPORT.md)

## Start in five minutes

**Make one boundary clearer.** Compare `examples/quadratic.txt` with `examples/refusal.txt` in the [first client guide](docs/QUICKSTART.md). Explain how a withheld prediction differs from rejecting a contradictory observation.

A useful first report could start like this.

> I changed one ordinate, kept the other three fixed and expected the CLI to exit with code 1. The actual result was…

Copy these fields into a local note. Replace the sample with your own observation. Keep negative results and incomplete attempts.

```text
Project, version and platform
Smallest synthetic input or study ID
Steps, in order
What I expected
What happened, including errors or withheld answers
One thing I would change
Checks I could not complete
```

## Choose a deeper task

- **Improve a refusal message.** Try the two [CLI inputs](examples). Can a first-time user identify why one fails? Quote one confusing message and propose wording that preserves its error status.
- **Check an invalid import during observation.** Add a test in [transfer_contract.rs](core/tests/transfer_contract.rs). Capture the active ranks and predictions, attempt an invalid profile after an observation and check that a refusal leaves both unchanged. Record the expected error variant.
- **Check a WebAssembly host.** Run the [parity suite](wasm/tests/parity.mjs) using the documented build. Include the runtime and first disagreement or the count checked.

## Where to take it

| You have | First step |
| --- | --- |
| A reproducible problem | Use the [problem form](https://github.com/yochaiak/soul-engine/issues/new?template=problem.yml) in this repository. |
| Agreement, disagreement or an incomplete replay | Use the [reproduction form](https://github.com/yochaiak/soul-engine/issues/new?template=reproduction.yml). Give the exact evidence, including failed checks. |
| A usage question | Check existing issues for related questions. Include a short example when asking for help. Identify Engine in the subject. |
| A design proposal | Use the [design form](https://github.com/yochaiak/soul-engine/issues/new?template=design.yml) before implementing a new dependency, target, incompatible contract or support commitment. |
| A sensitive finding | Stop public discussion and use [private reporting](SECURITY.md). |
| A concern about conduct | Follow the [conduct policy](CODE_OF_CONDUCT.md) privately. |

For a public report, choose a template in [GitHub Issues](https://github.com/yochaiak/soul-engine/issues/new/choose). If the host is unavailable, keep a local patch and use the independently verified alternate contact in the release record when available. No account is needed to make the change locally.

Use a short synthetic packet or a few rows of invented numbers. State which contract and target you exercised. Strip personal paths, access details, user data, private receipts, full logs and credentials. Never attach production data. Give the precise revision, platform, prerequisites, ordered steps, expected behavior and what happened instead.

## Test the change

A targeted Rust check is `cargo test --offline --locked -p soul-runtime`. The full parity check also needs Python 3.11+, Node and the local Wasm target. See [platform requirements](PORTABILITY.md). Run these checks from the repository root.

```sh
python3 -B tools/check.py --wasm
```

For a fix, supply one failing case before, a passing case after and one adverse control. For prose, walk through the changed steps in a fresh directory. Include limitations, untested configurations and observed costs. State which checks you skipped and why. Keep archived inputs, failed trials and older conclusions intact. Link any correction to its original record and explain exactly what changes.

## Send one focused patch

1. Start a topic branch in a local checkout of the reviewed version. Preserve credit and notices. State the origin, version, license and build impact of every added input, including media.
2. Read the [Developer Certificate of Origin 1.1](https://developercertificate.org/). Sign off each contribution only if you can certify it. **Your name and email in a public commit and sign-off are persistent.** Choose suitable project contact details before committing.
3. Run `git diff --check` before staging selected files. Then run `git diff --cached --check`, inspect `git diff --cached`, then use `git commit -s` yourself. A sign-off is a contribution statement. It grants no authority to publish a release.
4. Submit a focused [pull request](.github/PULL_REQUEST_TEMPLATE.md) or use `git format-patch -1 --stdout > ../contribution.patch` for a single-commit offline handoff. Inspect metadata and content before sharing. In a full checkout, `python3 -B .github/check_dco.py "$(git rev-parse HEAD^)" "$(git rev-parse HEAD)"` checks the latest non-merge commit's sign-off after a parent exists.

Contributors keep their copyright. Submit under the receiving file’s terms. Original code uses [AGPL-3.0-only](LICENSE). Ask before contributing materials with unclear terms. No assignment or separate commercial grant is requested.

The founder may accept a change, ask for one revision, defer it with a condition for reconsideration or decline with a reason. Include a narrower counterexample to reopen a technical decision. Read [governance](GOVERNANCE.md) for credits, conflicts and queue limits.
