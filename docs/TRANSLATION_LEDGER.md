# Translation ledger

This ledger measures the translated C source of the pinned upstream
`native/ct` game against the Rust port. Percentages are computed by
`cargo run --release --bin port-ledger` from the reference snapshot and
`tools/port-ledger/ledger.tsv`.

<!-- PORT-LEDGER:START -->
| Measure | Reference C bytes | Reference C lines | Coverage |
| :--- | ---: | ---: | ---: |
| Reference runtime C files (`native/ct/src/**/*.c`) | 2828628 | 83606 | 100.00% |
| Rust implementation present (verified + ported + partial) | 71439 / 2828628 | 2356 / 83606 | 2.53% |
| Rust verified by module tests | 43795 / 2828628 | 1407 / 83606 | 1.55% |

| Area | Reference bytes | Verified Rust bytes |
| :--- | ---: | ---: |
| data | 7120 | 1123 |
| input | 57949 | 3863 |
| system | 26141 | 20169 |
| video | 18640 | 18640 |
<!-- PORT-LEDGER:END -->
