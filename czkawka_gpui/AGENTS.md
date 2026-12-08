# czkawka_gpui - Architecture Guide

## Overview

`czkawka_gpui` is a desktop GUI frontend of `czkawka_core` built with GPUI Kit.
All scanning and file-operation logic lives in `czkawka_core`; this crate only
presents results and forwards user actions. The settings model, the row model
and the Fluent files are ported from `krokiet` into own copies under
`src/settings/` and `i18n/`, so both frontends read one user configuration.

---

## Rules specific to this crate

- UI is written in Rust with GPUI Kit components. There is no markup language
  and no build step.
- Every user-visible string goes through the Fluent loader (`flk!`), never a
  literal.
- Scans run on worker threads exactly as in `krokiet`; the UI thread only
  receives rows and progress.
- Design tokens live in `src/theme.rs`: Inter font, the kit spacing scale. Do
  not hard-code colors, font sizes or paddings elsewhere.
- Icons come from the Lucide set bundled with GPUI Kit. Add an SVG under
  `assets/icons/` only when no Lucide icon fits (the directory does not exist
  yet).
- No network access. The application must stay offline, as the project README
  promises.
- The crate stays buildable with `--no-default-features`: the only feature,
  `audio` (music preview through rodio), is optional.
- The root `AGENTS.md` applies too: `[AI] ` commit prefix, no em/en dashes,
  files at or below 500 lines, `just fix` must pass.

---

## Build and tests

```bash
CARGO_PROFILE_DEV_DEBUG=0 cargo build -p czkawka_gpui --all-features
CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test -p czkawka_gpui --all-features
CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo clippy -p czkawka_gpui --all-features --all-targets -- -D warnings
just fix
```

Always set the two profile variables: with debug info the test binary is too
large to link on a machine with 8 GB of memory. Without `--all-features` the
same commands skip the audio code.

Linux needs the same system libraries as any GPUI application: fontconfig,
Wayland or X11 headers and a working Vulkan driver. Tests that need a window
run headless; they never open a visible window.

---

## Source Layout

```
czkawka_gpui/
├── Cargo.toml                    # one optional feature: audio (rodio)
├── i18n.toml, i18n/              # Fluent files, one per language
├── assets/fonts/                 # Inter variable font (SIL OFL 1.1) and its license
├── examples/                     # spikes: 100k-row table, disk chart, glyph samples
└── src/
    ├── main.rs                   # Fonts, config path, theme, window, entry
    ├── lib.rs                    # Module list; screenshot_var / screenshot_value
    ├── i18n.rs                   # flk! macro, LANGUAGE_LOADER
    ├── theme.rs, fonts.rs        # Design tokens, bundled font
    ├── tabs.rs                   # ActiveTab (17 tabs), titles, icons
    ├── rows.rs                   # PlainRow: text cells, integer cells, tick, header
    ├── columns.rs                # Column table of every tool: header, width, alignment
    ├── sort.rs                   # Column sort ported from krokiet
    ├── common.rs                 # Split and join of u64 into two i32
    ├── shared_models.rs          # The tool of the last scan, one slot per tool
    ├── settings/                 # Ported settings model, presets, combo box items, store
    ├── scan/                     # One file per tool family; ScanData goes in, ScanOutcome
    │                              #   (rows, messages, summary) comes out
    ├── shell/
    │   ├── mod.rs                # Shell: tabs, start and stop of a scan
    │   ├── view.rs               # Sidebar, title bar, bottom bar
    │   ├── tool_view.rs          # One view per tool: table, ticks, compare, pending action
    │   ├── tool_bar.rs           # The two bars above the table
    │   ├── tool_actions.rs       # What the buttons do: remove, rename, move, export
    │   ├── results.rs, thumbnails.rs
    │   └── disk_view.rs          # Disk usage screen
    ├── dialogs/                  # Popup enum, the common Frame, selection rules, CSV export
    ├── file_actions/             # Delete, trash, rename, move, create directories
    ├── compare/                  # Image comparison overlay
    ├── disk_usage/               # Treemap and sunburst chart
    └── audio.rs                  # Music preview (feature audio)
```

---

## Gotchas

- `set_config_cache_path("Czkawka", "Krokiet")` must run before any settings
  code of `czkawka_core`, or the core panics. Tests set their own app name.
- `flk!` needs a literal key. A key chosen at runtime goes through
  `crate::i18n::LANGUAGE_LOADER.get(key)`.
- Clippy runs with `-D warnings` and forbids indexing and slicing (use `get`,
  `get_mut`, `strip_prefix`), `map_or(false, ..)` (use `is_some_and`), `#[allow]`
  (use `#[expect(lint, reason = "..")]`) and a `Task` that is dropped (call
  `.detach()`).
- A view cannot be read while it is drawn or updated. A dialog opened from
  render goes through `cx.defer_in(window, ..)` and `dialogs::open_for`, with
  the facts of the view read beforehand (`dialogs::Facts::of`).
- Dialog buttons: up to three answers fit the footer; more go in a wrapping
  row in the body (`dialogs::frame::Frame` handles this).
- Headless screenshots exist in debug builds only, through `CZKAWKA_GPUI_*`
  variables (`src/lib.rs`): `TAB`, `WINDOW` (`WxH`), `SCAN_PATH`, `AUTO_SCAN`,
  `DARK`, `DIALOG`, `COMPARE`, `SUNBURST`. Run them under Xvfb.
- Only `i18n/en/czkawka_gpui.ftl` is edited by hand. The other languages lack
  the newest keys and fall back to English.
- Scan paths inside a hidden folder (like `.omc`) find nothing; test trees go
  under `/tmp`.
