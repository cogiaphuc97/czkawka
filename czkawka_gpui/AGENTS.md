# czkawka_gpui - Architecture Guide

## Overview

`czkawka_gpui` is a desktop GUI frontend of `czkawka_core` built with GPUI Kit.
All scanning and file-operation logic lives in `czkawka_core`; this crate only
presents results and forwards user actions. It reuses the Fluent translation
files and the settings model of `krokiet`, so both frontends share one user
configuration.

---

## Rules specific to this crate

- UI is written in Rust with GPUI Kit components. There is no markup language
  and no build step.
- Every user-visible string goes through the Fluent loader (`flk!`), never a
  literal.
- Scans run on worker threads exactly as in `krokiet`; the UI thread only
  receives rows and progress.
- Design tokens live in `src/theme.rs`: Inter font, Lucide icons, the kit
  spacing scale. Do not hard-code colors, font sizes or paddings elsewhere.
- Icons come from the Lucide set bundled with GPUI Kit. Add an SVG under
  `assets/` only when no Lucide icon fits.
- No network access. The application must stay offline, as the project README
  promises.
- Keep the crate buildable with `--no-default-features` variants when features
  are added later.

---

## Source Layout

```
czkawka_gpui/
├── Cargo.toml
├── assets/
│   ├── fonts/          # Inter variable font (SIL OFL 1.1) and its license
│   └── icons/          # Application SVGs without a Lucide equivalent
└── src/
    ├── main.rs         # Entry point: fonts, assets, theme, window
    ├── fonts.rs        # Registers the bundled font with the text system
    ├── theme.rs        # Light and dark theme tokens
    └── shell/          # Shell view, one view per tool, the dialogs
```

---

## Build

```bash
cargo run -p czkawka_gpui
```

Linux needs the same system libraries as any GPUI application: fontconfig,
Wayland or X11 headers and a working Vulkan driver.

---

## Testing

```bash
cargo test -p czkawka_gpui
```

Tests that need a window use the `test-support` feature of `gpui-kit`.
