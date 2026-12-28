# Translation ledger

This ledger measures the translated C source of the pinned upstream
`native/ct` game against the Rust port. Percentages are computed by
`cargo run --release --bin port-ledger` from the reference snapshot and
`tools/port-ledger/ledger.tsv`.

<!-- PORT-LEDGER:START -->
| Measure | Reference C bytes | Reference C lines | Coverage |
| :--- | ---: | ---: | ---: |
| Reference runtime C files (`native/ct/src/**/*.c`) | 2828628 | 83606 | 100.00% |
| Rust implementation present (verified + ported + partial) | 0 / 2828628 | 0 / 83606 | 0.00% |
| Rust verified by module tests | 0 / 2828628 | 0 / 83606 | 0.00% |
<!-- PORT-LEDGER:END -->
