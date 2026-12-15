# HW Info (`io.gizlet.hw-info`) — Agent Guide

- One Rust + raylib 6.0 binary for Gizlet OS (`gizlet-os` feature, Runtime 1's `libraylib.so.600`). The desktop build is only for development and screenshots and reads `fixtures/r36max2` through `HW_INFO_ROOT`.
- `src/probe.rs` reads `/proc` and `/sys` relative to a root folder; keep every read optional (`N/A`, never a panic) and keep it free of window state so `./scripts/dev.sh test` runs headless against the fixture.
- Never read MAC or IP addresses, SSIDs, serial numbers, `cid` files or host names, and keep `sanitize_cmdline` dropping identifying boot arguments. `report::tests` checks the fixture's private values never reach a report.
- `src/vulkan.rs` forks before the window or any thread exists; keep it that way.
- Sensors that can block (thermal zones, the battery) are read on the `live` thread, never on the frame loop.
- Desktop test runs must not open visible windows: captures use hidden windows.
- Keep `gizlet.toml` and `Cargo.toml` versions aligned; pushing to `main` publishes a dev release, pushing tag `vX.Y.Z` publishes the stable release via `.github/workflows/store-ci.yml`.
