# Security and private reporting

Use [Security advisories for SOUL Engine](https://github.com/yochaiak/soul-engine/security/advisories) and select **Report a vulnerability**. Confirm the owner is `yochaiak` and the repository is `soul-engine` before entering information. If the private form is unavailable or you cannot verify the destination, keep evidence local until a trusted private route is restored. Never post sensitive details, credentials, receipts or unredacted logs in an issue, discussion or pull request.

## What needs a private report?

A rejected import changes predictions, untrusted input triggers unbounded work or a shipped artifact disagrees with its source. Also report unexpected permissions, false verification, lost work with exposure risk, mismatched downloads or a suspected compromised release key. Suspend use of the affected operation. Preserve the smallest safe evidence privately. Revoke exposed credentials through their issuer if you control them.

A useful first message contains these details.

- Product, version or source revision, artifact digest if relevant, and broad platform.
- Expected boundary, actual effect, potential impact and whether exposure may be ongoing.
- Minimal steps using invented data, and a safe way to contact you. Use a short synthetic packet or a few rows of invented numbers. State which contract and target you exercised.

If it is already public, give the location privately without quoting the contents. A normal reproducibility disagreement with no sensitive material belongs in [contributions](CONTRIBUTING.md).

## Response and recovery

The founder handles reports in batches and may suspend distribution or affected claims immediately. Security reports are accepted for 0.5.0 and the earlier 0.4.0, 0.3.2, 0.3.1, 0.3.0, 0.2.0 and 0.1.0 releases. There is no guaranteed response time. Track [current scope](MAINTAINERS.md). Affected users should disable the operation and keep their evidence and backups private. Only return to a previously verified compatible release if the state format permits recovery.

The maintainer should contain exposure, identify affected versions, privately coordinate remediation, verify a regression check and publish a dated advisory with safe steps and optional credit. Preserve the superseded version record. If signing material is compromised, suspend promotion and verify a revocation and replacement through an independent trust channel. A matching checksum alone cannot authenticate a publisher.
