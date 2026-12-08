---
section: added
---
- **Popups over macOS 26's glass** (zgx-desktop): a popup panel whose fill lets some through has an `NSGlassEffectView` behind it, its corners the panel's, where the system has one; `zgx_desktop::popup_glass()` says whether popups get it.
- **A `ui.native_menu` item takes a `subtitle`** (zgx-script, zgx-desktop, zgx): a smaller line under its text (macOS 14's; an older system shows none). In Rust, a `MenuItem`'s `subtitle`.
