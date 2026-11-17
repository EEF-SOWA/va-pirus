# VA Pirus handoff (2026-11-17)

Read `progress.md` first for status. This file is what you need to continue without the chat history.

## What this is
Polyphonic virtual analog synth for trance/euphoric sounds. nice-plug 0.4.2 + nice-plug-egui 0.6
(egui 0.37), VST3 + CLAP, sectioned egui editor. Architecture borrows from Diva-style VAs; it is an
original synth, not a clone of any product. Migration history: nih-plug until commit `4617ded`;
nice-plug in `862ab9c`. Parameter IDs did not change.

## State of the tree
- `main` at `45f2878`, pushed.
- **Uncommitted**: `src/lib.rs` has W3 (`osc2_drift_ratio`: field in `Voice`, set in `new_voice`, used where `dt2` is computed). Pending the user's listening verdict. Do not mix it into GUI commits.
- New, untracked: `progress.md`, this file, `tools/`. Commit with explicit paths, never `git add -A`, while W3 is in the tree.

## Commands
```bash
cargo test --release --lib                                        # 17 tests
cargo test --release --lib bench -- --nocapture --test-threads=1  # CPU per config
cargo xtask bundle va_pirus --release
rm -rf ~/Library/Audio/Plug-Ins/VST3/"VA Pirus.vst3" && cp -R "target/bundled/VA Pirus.vst3" ~/Library/Audio/Plug-Ins/VST3/
clap-validator validate --only-failed "target/bundled/VA Pirus.clap"   # expect 32 pass, 4 fail
```

## Files
- `src/dsp.rs`: no nih-plug types. Osc (polyBLEP), Supersaw (Szabo offsets/mix), Ladder (TPT, Pade tanh), OnePole, Adsr (with Kill stage), Decimator, Chorus.
- `src/lib.rs`: params, Voice, note handling, `render()`, tests, bench.
- `docs/`: `gui-roadmap.md`, `patches.md`, `research-roland-warmth.md`.
- `tools/`: `m5_patches.py` (loads the 5 patches into Live via ableton-cli; maps plain values to nih-plug normalized), A/B render tests to append to `lib.rs` temporarily (`render_test.rs`, `chorus_ab.rs`, read `AB_DIR`), analysis scripts (`ab.py`, `towav.py`, `levels.py`, `below_f0.py`; run with `uv run --no-project --with numpy --with soundfile python -I`).

## Rules the user set
- Reply in Korean (casual). Smallest change that works; no unrequested features.
- Features before GUI was the order; the user now wants GUI next, starting with picking a visual direction.
- Excluded scope: mod matrix, multiple filter models, preset browser, MPE. FX were excluded too; the Juno chorus is the one agreed exception.
- Param `#[id]`s are frozen. New enum variants go last. New params default to "no change" for old projects (Chorus defaults Off).
- Commit and push only when asked.

## Gotchas
- **Live caches the plugin binary**: restart Live after reinstalling a bundle or it runs the old build.
- **ableton-cli is on port 8766** (8765 is taken by another app on this Mac). Config is already set; plain `ableton-cli` works. Live control surface slot 2 = AbletonCliRemote.
- **Fast timing can't be read from Live meters**: record with `session capture` (audio track target) and analyze the wav.
- `session capture-tracks` can leave a track soloed; check solos afterwards.
- The user's Live set is saved as "virus" under `~/Documents/Ableton Live Projects/virus Project` with the 5 patch tracks (scenes 2 and 3).
- Smoothers read 0 in offline tests until `param.smoothed.reset(v)` is called.
- Tests can't set params without a host: build `VaPirusParams { field: ..., ..Default::default() }`.
- Changing DSP changes the sound the user approved. A/B method: render the same notes with old and new code to raw f32 (temporary `#[ignore]` test appended to `lib.rs`, old code via `git worktree`), compare null depth and band levels, give the user wavs in `target/ab/`. Scripts in `tools/`.

## Not verified
- Sustain/bend/mod wheel with a physical MIDI controller.
- Chorus and the CPU-optimized build inside Live (offline renders only).
- W3 by ear.
- Known bug: typing a plain number into Live's Hz param box is rejected (formatter parser).

## Next
1. Get the W3 verdict; commit or revert.
2. User picks 2-3 GUI directions (see `progress.md`); build one HTML mockup page comparing them.
3. G1 in `docs/gui-roadmap.md`: port `knob()` from `~/dev/multi-fx-rack/src/lib.rs` (around line 1665) into `src/editor.rs`, add vertical slider and segmented selector. Check idle repaint CPU early.
