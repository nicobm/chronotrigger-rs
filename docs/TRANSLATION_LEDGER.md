# Translation ledger

This ledger measures the translated C source of the pinned upstream `native/ct`
game against the Rust port. Percentages are computed by
`cargo run --release --bin port-ledger` from the reference snapshot
(`tools/port-ledger/reference.csv`, all `native/ct/src/**/*.c` files at commit
`367d40a22a172fa630348397a44741df9675ad70`) and
`tools/port-ledger/ledger.tsv`.

Statuses are conservative: `verified` requires at least one mapped Rust target
with tests, `ported` is wired implementation without meeting that test rule,
`partial` documents an approximation or pending part in notes, `enhanced`
marks native extras kept separate from the SNES-original target (wide view,
pause/quick-save, PlayStation movies and enhancement, restored language,
touch metadata, keyboard typing, native language switch), and `excluded`
marks modules not part of the Linux desktop target with a reason. Files absent
from `ledger.tsv` are unported. The ledger measures the translated C source,
not runtime or playability parity.

The gameplay target is the SNES-original behaviour record (`src/ct`/`asm/ct`).
The core coverage rows subtract both `enhanced` and `excluded` bytes. Enhanced
modules are retained and tested where listed, but do not count toward the SNES
target. The documented fixes to original SNES bugs in `native/ct` have been
audited against `src/ct`/`asm/ct` and deterministic original behaviours were
restored in the core; see [ORIGINAL_BUGS_AUDIT.md](ORIGINAL_BUGS_AUDIT.md) for
the restored behaviours and the documented safe-Rust limits where the original
depended on out-of-bounds/stale memory or hardware bank effects.

<!-- PORT-LEDGER:START -->
| Measure | Reference C bytes | Reference C lines | Coverage |
| :--- | ---: | ---: | ---: |
| Reference runtime C files (`native/ct/src/**/*.c`) | 2828628 | 83606 | 100.00% |
| Rust implementation present (SNES core, verified + ported + partial) | 2443846 / 2443846 | 72996 / 72996 | 100.00% |
| SNES-original core: Rust verified by tests | 2443846 / 2443846 | 72996 / 72996 | 100.00% |
| Enhanced native extras (kept separate, not part of the SNES target) | 289189 / 2828628 | 7929 / 83606 | 10.22% |
| Excluded phone/tablet touch modules (not ported) | 95593 / 2828628 | 2681 / 83606 | 3.38% |

> Scope: the SNES-original target is the certified SNES behaviour record; it is 100.00% translated and verified (2443846 / 2443846 bytes). The 289189 bytes of enhanced native extras (wide view scenery, pause/quick-save, PlayStation movies and movie enhancement, keyboard typing, native language switch, touch layout metadata) are kept as separate optional modules and are not part of the SNES target. 95593 bytes of phone/tablet touch overlay modules are not ported. The raw reference total is 2828628 bytes. The ledger measures translated reference source, not runtime/playability parity.

| Area | Reference bytes | SNES core verified | Enhanced extras | Excluded touch |
| :--- | ---: | ---: | ---: | ---: |
| battle | 239847 | 239847 | 0 | 0 |
| btlgfx | 608129 | 574417 | 1358 | 32354 |
| data | 66490 | 56154 | 10336 | 0 |
| field | 445237 | 419536 | 25701 | 0 |
| input | 102250 | 15675 | 86575 | 0 |
| menu | 470556 | 407317 | 0 | 63239 |
| movie | 94803 | 0 | 94803 | 0 |
| pause | 47507 | 0 | 47507 | 0 |
| scene | 228725 | 227275 | 1450 | 0 |
| sound | 102990 | 102990 | 0 | 0 |
| system | 48225 | 41261 | 6964 | 0 |
| video | 81816 | 72012 | 9804 | 0 |
| world | 292053 | 287362 | 4691 | 0 |
<!-- PORT-LEDGER:END -->
