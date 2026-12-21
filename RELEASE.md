# Releasing SOUL Engine

For the unsigned 0.2.0-rc.2 candidate, see the [candidate guide](docs/0.2.0-rc.2.md) and the accompanying source inventory and artifact hashes. The historical signature, identity and companion verification below applies to published 0.1.0.

The workflow runs the local workspace check and reports the legacy and projective WebAssembly checks separately. It has read-only repository access. The manual action also builds two source archives and compares them. Publication, deployment and production signing take place outside this workflow.

```sh
python3.11 -B tools/check.py --wasm
python3.11 -B tools/source_kit.py ../SOURCE.tar.gz
```

Use a clean checkout. The destination must be absent. Inspect the complete list with `tar -tzf ../SOURCE.tar.gz` before extracting into an empty directory. Compare the digest with independently authenticated release metadata. Production signing belongs to the maintainer. Preserve the exact source archive, lockfiles, notices, receipts and checks together. Never overwrite published versions. Withdraw an affected version, identify the bad digest, describe the safe action and publish a distinct corrected version.

The distribution build uses the [documented remapping](THIRD_PARTY_NOTICES.md). Confirm the exact module digest and require the paired Research kit to reproduce it.

## Maintenance

Read [security guidance](SECURITY.md) before sharing a report. Review grouped updates and changes to CI permissions with the same care as release code. If the current signer or distribution host becomes suspect, stop relying on it until the recovery authority authenticates the replacement on an independent channel.

## Verify 0.1.0 and its companion

Retrieve the named assets from [SOUL Engine](https://github.com/yochaiak/soul-engine/releases/tag/v0.1.0) and [SOUL Research](https://github.com/yochaiak/soul-research/releases/tag/v0.1.0). Save each set in a separate directory named for the project under `signed/`. Keep the two host-generated source links outside these directories. For each project, put `AUTHORIZATION.json` and `AUTHORIZATION.json.sig` in its own directory under `policies/`. Obtain the two trusted recovery public keys and latest authorization digests through a separate authenticated channel. Use the files `public/soul-engine-root.pub` and `public/soul-research-root.pub`. Verify the tool itself independently before running it.

With Python 3.11 and OpenSSH, repeat this check in the parent directory for each project. The example sets the product for SOUL Engine. Set `PIN` to that project's independently confirmed SHA-256 of AUTHORIZATION.json.

~~~sh
project=soul-engine
python3.11 -IBS tools/release.py verify "signed/$project" --root "public/$project-root.pub" --policy "policies/$project" --pin "$PIN" --product "$project" --version 0.1.0 --sequence 1 --epoch 1
~~~

Use independently authenticated copies of both release guides. Compare each verified `PAIR.json` with its companion. Both must list the same two source digests and two ZIP digests. `SOURCE.tar.gz` in each release corresponds to its named project tarball. Check only the original 406-file site ZIP against the verified `SITE-FILES.json`. Later [research editions](https://yochaiak.github.io/soul-research/docs/site-record.md.html) have separate inventories. Stop if the verification fails, trust has expired or either product, version or source differs.
