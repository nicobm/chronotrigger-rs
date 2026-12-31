# Translation ledger

This ledger measures the translated C source of the pinned upstream `native/ct`
game against the Rust port. Percentages are computed by
`cargo run --release --bin port-ledger` from the reference snapshot
(`tools/port-ledger/reference.csv`, all `native/ct/src/**/*.c` files at commit
`367d40a22a172fa630348397a44741df9675ad70`) and
`tools/port-ledger/ledger.tsv`.

Statuses are conservative: `verified` requires at least one mapped Rust target
with tests, `ported` is wired implementation without meeting that test rule,
`partial` documents an approximation or pending part in notes, and `excluded`
marks non-runtime or non-Linux-desktop code with a reason. Files absent from
`ledger.tsv` are unported. The percentage is translated reference source, not
a proof of full semantic parity; correctness also rests on module tests and
real-data checks.

<!-- PORT-LEDGER:START -->
| Measure | Reference C bytes | Reference C lines | Coverage |
| :--- | ---: | ---: | ---: |
| Reference runtime C files (`native/ct/src/**/*.c`) | 2828628 | 83606 | 100.00% |
| Rust implementation present (verified + ported + partial) | 1184854 / 2828628 | 35245 / 83606 | 41.89% |
| Rust verified by module tests | 1082593 / 2828628 | 32154 / 83606 | 38.27% |

| Area | Reference bytes | Verified Rust bytes |
| :--- | ---: | ---: |
| btlgfx | 283788 | 252959 |
| data | 66490 | 66490 |
| input | 57949 | 3863 |
| menu | 4807 | 0 |
| movie | 49352 | 49352 |
| pause | 47507 | 47507 |
| scene | 212671 | 212671 |
| sound | 102990 | 100217 |
| system | 30453 | 20169 |
| video | 81816 | 53347 |
| world | 291276 | 276018 |
<!-- PORT-LEDGER:END -->
