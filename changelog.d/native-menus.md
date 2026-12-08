---
section: added
---
- **`ui.native_menu` shows a menu the system draws and tracks** (zgx-script, zgx-desktop, zgx): on macOS an `NSMenu`, popped up at a point (a context menu) or over a control with the selected item on it (a pop-up button's menu). A script describes it as data (`id`, `label`, `disabled`, `checked`, `shortcut`, `image`, `destructive`, `submenu`, `separator`, `header`) and gets a promise of the chosen item's `id`, or of nil if it closed with none. Where the system shows none (Windows, Linux, headless, off-screen, a plugin) it returns nil at once and the script draws `ui.menu`. The menu pops up from the run loop, between winit's events, so the window draws on and its timers run while it is open; a Rust host reaches it as `Platform::pop_up_menu`.
