# Port rules

Behavior the port must keep exactly, learned from corrections. Every agent prompt rust-anything writes includes these rules. Edit them by hand, or add one with `rust-anything rules --add`.

- The shipped game is pure safe Rust 2024, Linux/Wayland/Vulkan-first (optional pure GL/EGL), oxisound-pulse audio: never leave a C bridge, C game code or C library in the final port.
- Port behavior exactly from jeff-strutb/chronotrigger native/ct, including fixed-point arithmetic, ordering, intentional quirks and sound/timing behavior; do not invent rules or improvements.
- No unsafe code, no unwrap/expect/panic!, no todo!/unimplemented! stubs in runtime code; use owned cloneable state and explicit Option/Result errors.
- No copyrighted Chrono Trigger ROM, game.dat, text, art or audio data may be committed; tests must use synthetic fixtures or the player's local data outside the repo.
- All repository tools, generators and tests are written in Rust; do not add Python/shell/JS scripts.
