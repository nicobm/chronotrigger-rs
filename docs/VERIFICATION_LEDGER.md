# Verification ledger

This ledger tracks golden format/pipeline checks and required headless/live
scenarios backed by real Rust tests and tooling. It is computed by
`tools/bin/verify-ledger.rs`; no Python, shell scripting or manual counting is
used for the published numbers.

<!-- VERIFY-LEDGER:START -->
| Metric | Covered | Required | Coverage |
| :--- | ---: | ---: | ---: |
| Golden format / pipeline checks | 37 | 37 | 100.00% |
| Headless scenarios | 3 | 3 | 100.00% |
| Live-asset scenarios | 2 | 2 | 100.00% |
| All required scenarios | 5 | 5 | 100.00% |
<!-- VERIFY-LEDGER:END -->
