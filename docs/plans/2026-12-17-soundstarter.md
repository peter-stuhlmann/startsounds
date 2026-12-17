# SoundStarter Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Cross-platform tray tool that plays a custom sound when a chosen program starts or exits, as specified in `2026-12-17-soundstarter-design.md`.

**Architecture:** Tauri 2 app. Pure Rust core (`crates/core`, state machine + runtime loop over port traits), OS adapters (`crates/platform`), Tauri wiring (`src-tauri`), Svelte 5 settings window (`src/`) created on demand.

**Tech Stack:** Rust 1.95, Tauri 2, rodio, windows-rs, objc2, libpulse-binding · Svelte 5, TypeScript 5.9, Vite, Vitest, Testing Library, axe-core.

Execution: frontend (Task 7) runs in parallel in a subagent; everything else in the main session. TDD for all logic. No git commits unless the user asks.

---

### Task 1: Workspace scaffold
- Create: `Cargo.toml` (workspace, shared lints: clippy pedantic, `unwrap_used`/`expect_used` deny), `rustfmt.toml`, `.gitignore`, `crates/core/Cargo.toml`, `crates/platform/Cargo.toml`.
- Verify: `cargo check --workspace` passes.

### Task 2: Core model + validation
- Create: `crates/core/src/model.rs` (Settings, Profile, Rule, SoundSpec, SoundSource, Program, Hotkeys, BuiltinSound, ProgramId), `validation.rs`.
- Tests first: serde round trip in camelCase matching the design contract; first-run defaults; every validation rule rejects/accepts.
- Verify: `cargo test -p soundstarter-core`.

### Task 3: Persistence
- Create: `settings_store.rs` (FileSettingsStore: missing → defaults, corrupt/newer → backup + defaults + warning, atomic save), `journal.rs` (FileMuteJournal).
- Tests with `tempfile` directories, including unreadable/corrupt cases.

### Task 4: Process tracking + timeline
- Create: `process.rs` (ProcessInfo, ProgramTracker: snapshot diff → Started/Exited at program level, baseline, descendants for mute targets), `timeline.rs` (gain curve, max duration fade = min(2 s, max/2), quick stop fade 150 ms, perceptual volume).
- Tests: baseline suppresses start, multi-instance counts, exit of last instance, descendants, fade math edges (max 0, max 1 s, stop during fade).

### Task 5: Engine
- Create: `engine.rs` (Input/Command/Effect, handle(), next_wakeup()).
- Tests: rule start/exit sounds, quiet mode, profile switching, replacement, last-wins per snapshot, mute target only with capability + checkbox, restore on end/stop/replace, test sound ignores quiet mode, settings replace/validation errors, playback failures.

### Task 6: Runtime + ports
- Create: `ports.rs` (traits), `runtime.rs` (message loop with recv_timeout, effect execution, journal recovery on start, notification dedupe per file).
- Tests with fake ports and real channels (short timeouts).
- Verify: `cargo llvm-cov -p soundstarter-core --fail-under-lines 100`.

### Task 7 (subagent): Settings window
- Create: `package.json`, `vite.config.ts`, `tsconfig.json`, `svelte.config.js`, `eslint.config.js`, `.prettierrc`, `index.html`, `src/**`.
- Contract: design doc §6, UI: §8, a11y: §9.
- Verify: `npm run lint`, `npm run check`, `npm test` (coverage thresholds 100 %), `npm run build`.

### Task 8: Platform adapters
- `crates/platform/src/{lib.rs, audio.rs (rodio player), builtin.rs}` shared.
- Windows: `windows/{processes.rs (Toolhelp snapshot), muter.rs (Core Audio sessions), programs.rs (visible windows, version info)}`.
- Linux: `linux/{procfs.rs (pure parsers + cached /proc scan), muter.rs (libpulse), programs.rs}`.
- macOS: `macos/{processes.rs (NSWorkspace notifications), muter.rs (Core Audio process taps), programs.rs (running apps, Info.plist)}`.
- Tests: pure parsers everywhere; integration tests on the native OS (spawn a process and see it; mute own audio session).

### Task 9: Built-in sounds + icons
- Create: `scripts/generate-sounds.mjs` (deterministic synth → `src-tauri/resources/sounds/*.wav`), `scripts/icon.svg`, tray icon variants; run `tauri icon`.

### Task 10: Tauri wiring
- Create: `src-tauri/{Cargo.toml, build.rs, tauri.conf.json, capabilities/default.json, src/main.rs, src/lib.rs, src/tray.rs, src/commands.rs, src/window.rs, src/hotkeys.rs, src/cli.rs}`.
- Plugins: single-instance, autostart, global-shortcut, dialog, notification, log.
- Verify: `npm run tauri build` on Windows; start the exe, check it stays alive, idle RAM ≤ 20 MB, a notepad rule plays a sound (log).

### Task 11: Cross-platform verification + CI
- Linux: Docker build + tests (`cargo test --workspace`, `cargo clippy`).
- macOS: `cargo check --target aarch64-apple-darwin` where possible.
- Create: `.github/workflows/ci.yml` (matrix windows/macos/ubuntu: lint, test, coverage, build).

### Task 12: Docs + final review
- Create: `README.md` (German: use, install, build, CLI, a11y, limits).
- Code review pass (superpowers:code-reviewer), fix findings, final full verification run.
