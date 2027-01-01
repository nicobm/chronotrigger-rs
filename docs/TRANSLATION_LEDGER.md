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
| Rust implementation present (verified + ported + partial) | 2640979 / 2828628 | 78352 / 83606 | 93.37% |
| Rust verified by module tests | 2610918 / 2828628 | 77637 / 83606 | 92.30% |

| Area | Reference bytes | Verified Rust bytes |
| :--- | ---: | ---: |
| battle | 239847 | 239847 |
| btlgfx | 608129 | 575775 |
| data | 66490 | 66490 |
| field | 445237 | 440584 |
| input | 102250 | 19538 |
| menu | 470556 | 407317 |
| movie | 94803 | 64742 |
| pause | 47507 | 47507 |
| scene | 228725 | 228725 |
| sound | 102990 | 102990 |
| system | 48225 | 48225 |
| video | 81816 | 81816 |
| world | 292053 | 287362 |
<!-- PORT-LEDGER:END -->
