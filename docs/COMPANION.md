# Run the same experiment in a browser

Use the paired SOUL Research release, which owns the one downloadable lab. Open `soul-demo.html` there or run `python3 -B tools/preview.py` from its root and visit the printed loopback address. Never paste a private input. The lab creates its own synthetic observations. A saved receipt contains synthetic data and browser metadata.

| Question | File inside the Research kit |
| --- | --- |
| What was fixed before the 64-observation trial? | `studies/transfer/protocol.md` |
| What happened, including adverse cases? | `studies/transfer/report.md` |
| What changed at 32 observations? | `studies/budget/report.md` |
| Which shortcut did the original design allow? | `studies/learning/FINDINGS.md` |
| What happens if a later lesson is the first informative one? | `studies/learning/explore.html` |
| How can I check the verdict? | `tools/verify_transfer.py` for native receipts and `tools/verify_browser.py` for web receipts |

The reviewed WebAssembly module is 20,591 bytes. Check its [digest and rebuild steps](../THIRD_PARTY_NOTICES.md). The source tree for that module also travels in the Research kit. Use [the terminal example](../examples/transfer.py) here to try transfer without another download.
