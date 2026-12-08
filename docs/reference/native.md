# Web views, terminals, commands: webview, web, terminal, term, command

Native content laid out as nodes, and the app's menu commands. A web view is a WebKit page (macOS), a WebView2 page (Windows, the desktop host's `webview2` feature) or a WebKitGTK page drawn as an image (Linux, the `webkitgtk` feature, which `zgx-run` has; see [the Linux notes](../linux.md#web-views)), and a terminal is drawn by zgx (every platform, the desktop host's `terminal` feature, which zgx-run turns on) or is a Ghostty surface (macOS, the `ghostty` feature, which wins there); each is placed, sized, rounded and clipped like any node, and zgx draws over it (a frosted popover over a page works). Without a native host (headless, other platforms) each shows a labelled placeholder box and its controller still answers. Pages and sessions belong to the host, not to a run, so a reload keeps them.

```luau
ui.webview(props: WebViewProps) -> Node
ui.web(opts: WebOptions?) -> Web
ui.web(id: string, opts: WebOptions?) -> Web
ui.terminal(props: TerminalProps) -> Node
ui.term(id: string, opts: TermOptions?) -> Term
ui.command(opts: CommandOptions) -> ()
```

| Function | |
| --- | --- |
| `webview` | shows a page: its own, or a `ui.web` controller's (`web = …`) |
| `web` | a page's controller, usable before and after its view mounts. `ui.web(opts)` makes a page for this run; `ui.web(id, opts)` returns the host's page for `id`, made with `opts` the first time, kept across reloads until `web:close()` |
| `terminal` | shows a session (`term = ui.term(id)`) |
| `term` | the session for `id`, started the first time with `opts`; later calls return the same session, their handlers replacing the previous run's |
| `command` | an app command: the host shows it as a menu item (`ScriptHost::commands`) and runs it when chosen, its key working wherever focus is |

## Web view options

`ui.webview` takes these, `ui.web` the first seven, and any [property](properties.md) and [event](events.md):

| Option | Type | Default | |
| --- | --- | --- | --- |
| `transparent` | `boolean` | `false` | no page background of its own: the node's shows where the page is transparent |
| `profile` | `string` | `"default"` | `"default"` shares cookies and storage, `"ephemeral"` keeps nothing, any other name is a persistent store of its own |
| `inspectable` | `boolean` | `true` in debug builds | Web Inspector (`web:devtools()`) |
| `user_agent` | `string` | WebKit's | |
| `messages` | `boolean` | `true` | the page's `window.zgx.postMessage(value)` reaches `on_message` |
| `new_windows` | `boolean` | `true` | `window.open` and `target=_blank` reach `on_new_window` (and open nothing) |
| `accelerated` | `boolean` | `true` | Linux only (macOS and Windows ignore it): `false` paints the page on the CPU and uploads only what each frame changed, far cheaper for a page that animates a little, but draws no `backdrop-filter` and flattens 3D transforms ([what it saves](../native-surfaces.md#what-a-linux-page-frame-costs)) |
| `web` | `Web` | a page for the node | a controller, so the page outlives the node (a tab switched away and back) |
| `src` | `Reactive<string>` | none | the URL; the page navigates when it changes |
| `html`, `base_url` | `string`, `string?` | none | a page from markup, loaded once |
| `on_navigate` | `(e: WebEvent) -> ()` | none | `e` is `{ kind, url }`, `kind` one of `"started"`, `"committed"`, `"finished"`, `"failed"`, `"changed"` |
| `on_load` | `(url: string) -> ()` | none | a navigation finished |
| `on_title` | `(title: string) -> ()` | none | |
| `on_message` | `(value: any, origin: string, main_frame: boolean) -> ()` | none | what the page posted, as Luau data, and who posted it: the sending frame's origin (`https://example.com`) and whether it is the top frame. Any page the view shows, and any iframe in it, can post: check `origin` before acting on a message |
| `on_error` | `(url: string, err: string) -> ()` | none | a navigation failed, or the page's process ended (`url` empty) |
| `on_new_window` | `(url: string) -> ()` | none | |
| `on_download` | `(d: Download) -> ()` | none | a download the page started (a `download` link, an attachment): `d.url`, `d.name` (as the page or its server suggests it) and `d.mime`; save it with `d:save_to(file, opts?)` (a file the user picked, from `ui.save_file`) or `d:ask(opts?)` (the save dialog suggesting `d.name`: a promise of the file saved to, or nil), or `d:cancel()`. Internal, subject to change: `d:save_temp(opts?)` saves it with no dialog in the folder the host names for downloads (`ScriptHost::download_dir`; it raises until one is named), under `d.name` made unique, and gives a promise of the file once it is whole, readable like a picked one, or nil if it stopped; the browser's own request and cookies fetch it, on macOS, Windows and Linux alike (zgx-dom has no web view, so no such path). `opts` takes `on_progress(received, total)` and `on_finish(ok, err)`. All three need the Files grant. Without `on_download`, and for a `d` never answered, nothing is saved: a page never starts a download into the user's folders without the app deciding |

A `Web` controller's `url`, `title`, `loading`, `progress`, `can_go_back`, `can_go_forward`, `focused`, `error`, `full_screen` (an element of the page is full screen: on macOS in WebKit's window over the screen, on Windows and Linux filling the node, which an app grows to show it so) and `pointer` (`{ x, y }` in points while the pointer is over the page, else nil) are tracked like state: a text or computed reading them follows the page. Its methods: `load(url)`, `html(html, base_url?)`, `back()`, `forward()`, `reload()`, `stop()`, `focus()`, `blur()`, `devtools()`, `exit_full_screen()`, `zoom(z)`, `run(js)`, `eval(js, function(value, err) … end)` (the script's value as Luau data, or nil and the error), `clear_site_data(url)` (a promise of how many records went: everything the page's profile keeps for the url's site, its domain and those under it, for every web on the profile; open pages keep what they hold until they reload; on Windows, storage of the site's other subdomains stays), and `close()`.

## Terminal options

`ui.term` takes these; `ui.terminal` takes `term` and any property and event:

| Option | Type | Default | |
| --- | --- | --- | --- |
| `term` (`terminal`) | `Term` | required | the session to show |
| `command` | `string` | the login shell | a command line |
| `cwd` | `string` | home | where it starts; `"~"` is home |
| `env` | `{ [string]: string }` | none | added to the environment |
| `font_size` | `number` | 13 (Ghostty's own, under Ghostty) | points |
| `on_title` | `(title: string) -> ()` | none | the program set its title (OSC 0/2) |
| `on_pwd` | `(pwd: string) -> ()` | none | the shell reported its directory (OSC 7) |
| `on_process` | `(name: string) -> ()` | none | the foreground program changed |
| `on_exit` | `(code: number) -> ()` | none | its process ended |
| `on_close` | `(alive: boolean) -> ()` | none | it asks to close: its process exited (`alive = false`), or a close binding ran with something still running |
| `on_bell` | `() -> ()` | none | |
| `on_command` | `(exit_code: number?, duration_ms: number) -> ()` | none | a command finished (shell integration) |
| `on_notify` | `(title: string, body: string) -> ()` | none | the program asked for a notification |
| `on_clipboard_read` | `(request: ClipboardReadRequest) -> ()` | none | the program asked to read the clipboard (OSC 52): `request:allow()` gives it the clipboard's text, `request:deny()` (or letting the request go) nothing; answer at once or after asking the user. Without it, Ghostty asks with a dialog of its own and the engine-drawn terminal denies |

A `Term`'s `id`, `title`, `pwd`, `process`, `pid`, `focused`, `bell` (it rang since it last had focus), `progress` (OSC 9;4: 0 to 1, negative while indeterminate, nil when none), `exited` (the exit code, once it ended), `columns`, `rows` and `pointer` are tracked like state. Its methods: `focus()`, `blur()`, `input(text)` (as typed: `"ls\r"` runs ls), `paste(text)`, `binding(action)` (a Ghostty binding action: `"copy_to_clipboard"`, `"clear_screen"`, `"increase_font_size:1"`), `needs_confirm()` (whether closing would end something other than an idle shell), `snapshot(max_width?)` (a picture of what it shows now, at most `max_width` pixels wide, 480 if not given: the `src` of a `ui.image` showing it, as `"host:…"`, replaced by each call and forgotten as it closes; nil before it shows or where the platform takes none, macOS taking it from Ghostty's last frame) and `close()`.

A terminal's colours come from the theme where it shows, through the tokens `$terminal.foreground`, `$terminal.background`, `$terminal.cursor`, `$terminal.cursor_text` (text under a block cursor), `$terminal.selection_background`, `$terminal.selection_foreground` and `$terminal.ansi.0` to `$terminal.ansi.15` (the ANSI colours by number; 8 to 15 are the bright ones). No built-in theme sets them, and an unset one keeps the terminal's own colour. Under Ghostty that is the user's Ghostty configuration (`foreground`, `background`, `cursor-color`, `cursor-text`, `selection-background`, `selection-foreground`, `palette`), which the tokens set go over. In the engine-drawn terminal it is its built-in palette. A theme switch, a followed system appearance or a `theme` over the node recolours what the terminal shows live, scrollback included, without restarting the program: `ui.terminal { term = term, theme = { ["terminal.foreground"] = "#202124", ["terminal.ansi.1"] = "#b00020" } }`. Ghostty's colours are opaque, so a token's alpha is dropped there. A VS Code theme sets these tokens from its `terminal.*` colours.

## Command options

| Option | Type | Default | |
| --- | --- | --- | --- |
| `id` | `string` | required | unique among the run's commands |
| `title` | `string` | the id | the menu item's text |
| `menu` | `string` | `"File"` | `"File"`, `"Edit"`, `"View"`, `"Window"` or any other menu |
| `key` | `string` | none | modifiers and a key joined by `+`: `"cmd+shift+d"`, `"cmd+alt+arrowleft"`, `"cmd+["`, `"ctrl+tab"`. `cmd` is Command on macOS and Control elsewhere; `super` names the Windows or Super key itself. `ui.shortcut_text(keys)` shows keys as the platform does (`"cmd+shift+z"`: ⇧⌘Z on macOS, Ctrl+Shift+Z elsewhere), for a tooltip or a list of keys |
| `run` | `() -> ()` | required | called when it is chosen |
| `separator` | `boolean` | `false` | a separator line in `menu` instead of a command (`id` and `run` are not needed) |

Commands are the app's menu bar, and their keys are its menu items' shortcuts: `zgx run` (and `zgx_run::run_hosting`, for a Rust host serving its script a fetcher or actions) installs them. A Rust host that makes its own window gets the same with `zgx_run::serve_commands(&host, cx)` in its `Application::run`, keeping the effect it returns; headless, a test runs a command with `ScriptHost::run_command(id)`.

## Windows

```luau
ui.window(opts: WindowOptions) -> ()
ui.windows(list: State<{ any }>, build: (item: any) -> ItemWindow, opts: { key: ((any) -> string | number)?, on_close: ((any) -> ())? }?) -> ()
```

`ui.window { id, open = state, node }` declares a window of the app's own, a settings window say: it is open while `open` is true, closing it sets `open` false, and its node is its content. Declared at a script's top level, as commands are, each load declares them again; what a window shows follows reloads. The windows share the app's state: a switch in the settings window changes what the main window shows (and `ui.theme.set` restyles every window). `zgx-run` opens them, and a Rust host opens them from `ScriptHost::windows()` with `ScriptHost::window_view(id)` (`zgx_run::follow_windows` does both).

| Option | Type | Default | |
| --- | --- | --- | --- |
| `id` | `string` | required | unique among the run's windows |
| `open` | `State<boolean>` | required | the window shows while true |
| `title` | `string` | the id | |
| `width`, `height` | `number` | `480`, `360` | points |
| `frame_autosave` | `string` | none | its frame saved under this name as it moves and resizes, and reopened where it was left (macOS, Windows, X11; on Wayland its size and maximized state) |
| `tabbing` | `"automatic"`, `"preferred"`, `"disallowed"` | `"automatic"` | AppKit's window tabs (macOS): as the user's setting says, always, or never (a window with tabs of its own) |
| `under_pointer` | `{ number }` | none | where it opens: its top-left this far up and left of the pointer, as `on_drag_outside`'s `{ e.grab_x, e.grab_y }`, so a tab torn off stays under the grab (macOS, Windows, X11) |
| `min_width`, `min_height`, `max_width`, `max_height` | `number` | none | its smallest and largest size in points, each width with its height; the same for both makes a window of fixed size that window managers (Raycast, Rectangle) can still move, which they refuse for one that isn't resizable |
| `visible` | `boolean` or `State<boolean>` | shown | false: made hidden, its content laid out and drawn meanwhile, and shown whole the moment it turns true (on Wayland, where a window appears as it first draws, its first frame is drawn as it shows: whole, with no blank frame, a frame's time later; on X11 its theme's background shows for the few milliseconds from its mapping to its first frame) |
| `[1]` | `Node` | required | its content |

```lua
local settings = ui.state("settings", false)
local dark = ui.persist("dark", true)
ui.command {
	id = "settings",
	title = "Settings…",
	key = "cmd+,",
	run = function()
		settings:set(true)
	end,
}
ui.window {
	id = "settings",
	title = "Settings",
	width = 420,
	height = 240,
	open = settings,
	ui.column { p = 24, ui.checkbox { label = "Dark appearance", value = dark } },
}
return ui.button { on_click = ui.set(settings, true), "Settings…" }
```

### A window an item

`ui.windows(list, build, { key, on_close })` is a window an item of a list, as `ui.each` is a row an item: a detail window per photo, a tab torn off into a window of its own. An item's window opens as the item appears in the list and closes as it leaves. `build(item)` gives its options, `ui.window`'s without `id` and `open`, and its content, once, as the item first appears; what the content reads follows state as any node does. `key(item)` names an item (its `id` field by default): an item that keeps its key keeps its window. A person closing a window calls `on_close(item)`, for the app to let the item go; until it does, the window stays closed. Declared at the top level, as `ui.window` is, and a reload keeps the windows whose items are still in the list.

```lua
local details = ui.persist("details", {} :: { { id: string, name: string } })
ui.windows(details, function(photo)
	return {
		title = photo.name,
		width = 480,
		height = 360,
		frame_autosave = `detail:{photo.id}`,
		ui.column { p = 16, ui.text { photo.name, literal = true } },
	}
end, {
	on_close = function(photo)
		details:update(function(list)
			local kept = {}
			for _, d in list do
				if d.id ~= photo.id then
					table.insert(kept, d)
				end
			end
			return kept
		end)
	end,
})
return ui.button { on_click = function() details:push({ id = "p1", name = "Harbour" }) end, "Open Harbour" }
```

A list in `ui.persist` reopens its windows on the next launch, each where `frame_autosave` left it.

### A window's own state

`ui.window.active`, `shown` and `size` are the app's main window's. A window of its own reads its own through `win`: `build(item, win)` for `ui.windows`, and content given as `function(win)` for `ui.window` (`ui.window { id, open, function(win) return … end }`). `win.active`, `win.shown` and `win.size` are read-only states, kept as the system says: a detail window dims its toolbar while another is in front, and a command acts on the window whose `win.active` is true. A `build` that takes no `win`, and plain content, make none.

### The title bar

```luau
ui.window.titlebar_area: State<WindowRect?>
ui.window.controls: State<WindowRect?>
```

Content under an inset or hidden title bar stays clear of the window's own buttons by reading where it may draw, as the web's Window Controls Overlay gives it. `ui.window.titlebar_area` is the strip the title bar leaves, less the window's buttons. `ui.window.controls` is the buttons. Each is `{ x, y, width, height }` in points from the window's top left, or nil for a standard title bar and in fullscreen. On macOS they are AppKit's traffic lights where they are (a `zgx.json`'s `traffic_lights` places them) and the strip beside them, 40 points tall or as tall as centres the lights where they sit lower. Both follow resizes, scale and fullscreen. `zgx run` keeps them; a Rust host passes its window's with `ScriptHost::window_chrome`.

```lua
return ui.row {
	h = 44,
	window_drag = true,
	items = "center",
	-- Clear of Windows' buttons at the right, or macOS's at the left.
	pl = function()
		local area = ui.window.titlebar_area:get()
		return if area then area.x + 12 else 84
	end,
	pr = function()
		local area, buttons = ui.window.titlebar_area:get(), ui.window.controls:get()
		return if area and buttons and buttons.x >= area.x + area.width then buttons.width + 12 else 12
	end,
	ui.text { "Title" },
}
```

### Full screen

```luau
ui.window.full_screen: State<boolean>
ui.window.full_screen_transition: State<{ phase: "entering" | "leaving", duration: number }?>
ui.window.maximized: State<boolean>
```

`ui.window.maximized` is whether the window is maximized, read-only and followed, for what a window draws at its edges only while it floats.

`ui.window.full_screen` is whether the window is in full screen, however it went in or out: the green button, Ctrl+Cmd+F, the View menu, Mission Control, or a script. On macOS it turns as the window begins going in or out. `ui.window.full_screen_transition` is the transition while one runs (macOS animates it, `set_fullscreen`'s too): `phase` is `"entering"` or `"leaving"`, and `duration` is about how many seconds it takes (AppKit doesn't say: as long as the last one that way took, about 0.55 at first). It begins just before `full_screen` turns, and is nil once the window is there. It is nil always on Linux and Windows, where `full_screen` changes at once. Both are read-only.

In full screen macOS hides the traffic lights, and `ui.window.controls` is nil. Through a transition `controls` and `titlebar_area` already say where they end up: nil from the moment the window begins going in, and their place out of full screen from the moment it begins coming out. A title bar laid out around them can slide over as they go:

```lua
return ui.row {
	h = 44,
	window_drag = true,
	items = "center",
	-- Clear of the traffic lights, flush once full screen hides them,
	-- eased about as long as AppKit's animation.
	pl = ui.tween(ui.window.full_screen, { duration = 500, from = 84, to = 12 }),
	ui.text { "Title" },
}
```

Something timed by hand (an `anime` animation) can read the transition's own `duration` as it begins.

AppKit animates a snapshot of the window through the transition, and shows the window itself again as it ends. What is drawn meanwhile keeps the content current, but is not on the screen: a tween runs behind the snapshot, and the window shows it finished. `ui.window.shown` stays true through the transition; a window still covered once it is over counts as covered then.

`zgx run` keeps both; a Rust host passes its window's with `ScriptHost::window_full_screen` (`WindowInfo::fullscreen` and `WindowContext::full_screen_transition`).

### Popups open

```luau
ui.window.popups: State<{ { x: number, y: number, w: number, h: number, kind: string } }>
```

The menus, popovers and tooltips open, each with its box in window points and its `kind` (`"menu"`, `"popover"` or `"tooltip"`), followed as they open, close and move: for placing something clear of an open menu. Read-only; `zgx run` keeps it, and a Rust host with `ScriptHost::window_state`. In the browser (zgx-dom) the browser's top layer holds popups, and the list stays empty.

### Zoom

```luau
ui.window.zoom: State<number>
ui.window.zoomable: State<boolean>
```

The app's window zooms as a browser's page does: Cmd+= or Cmd++ zooms in, Cmd+- out and Cmd+0 back to 100% (Ctrl elsewhere), through Chrome's levels from 25% to 500%, and its content reflows in the smaller or larger viewport, text and paths drawn crisply. `ui.window.zoom` is the zoom (1 at 100%): it follows the keys and the View menu's items, and setting it zooms the window (`ui.window.zoom:set(1.25)`). `ui.window.zoomable:set(false)` turns the keys off; a `ui.command` with one of the keys keeps it either way. `zgx run` keeps both; a Rust host passes its window with `ScriptHost::window_zoom`.

### Visible

```luau
ui.window.visible: State<boolean>
```

Whether the app's window shows. zgx.json's `"visible": false` opens it hidden, for an app that plays an intro of its own first: meanwhile its script runs, its state stays current and its content is laid out and drawn once, and then it draws nothing more until `ui.window.visible:set(true)` shows it, whole, with what changed since drawn before it appears. A Rust host passes its window with `ScriptHost::window_visible`.

### Size

```luau
ui.window.size: State<{ width: number, height: number }>
```

The app's window's size in points, read-only, followed as the window resizes, zooms or moves between displays, as the web's `innerWidth` and `innerHeight` are. It is for decisions layout can't make: a sidebar collapsing to icons below a width, a menu taking the place of tabs. Sizes themselves are layout's (percentages, `grow`, `min_w` and `max_w`), which follows a resize without the script, and `zgx lint` reports an element's size computed from it (`window-size-layout`). A ref's `width` gives the room one element has. A plugin reads it too, with no grant (a picture fitted to the window), and of `ui.window` reads it alone. `zgx run` keeps it; a Rust host passes its window's `WindowContext::viewport` with `ScriptHost::window_size`.

```lua
local narrow = ui.computed(function()
	return ui.window.size:get().width < 700
end)
return ui.row {
	ui.column {
		w = function()
			return if narrow:get() then 48 else 240
		end,
		ui.text { "Sidebar" },
	},
	ui.column { grow = 1, ui.text { "Content" } },
}
```

### Notifications and badges

```luau
ui.window.active: State<boolean>
ui.window.shown: State<boolean>
ui.notify(opts: { title: string, body: string?, tag: string?, on_click: (() -> ())? }) -> Promise<nil>
ui.badge(count: number | string | nil) -> boolean
```

`ui.window.active` says whether the app's window is the active one, its keys going to it; `ui.window.shown`, whether it shows (not hidden, minimized or covered), as the web's `document.hasFocus()` and `document.visibilityState` do. Both are read-only and follow the window. `zgx run` keeps them; a Rust host passes its window with `ScriptHost::window_state`. What arrives while either is false is worth telling the person of:
- `ui.notify { title, body, tag }` shows a system notification, as the web's `Notification` does. The promise settles once the system has it, or rejects with a `UiError` saying why not: `kind` `"unsupported"` where this system shows none for the app, `"denied"` where the person has not allowed them. One with the same `tag` replaces the last (a conversation's newest message, not one for each). `on_click` runs when the person clicks it, the app's window brought forward first: open the conversation it is about. A click is heard while the app runs.
- `ui.badge(n)` puts a count on the app's icon, as `navigator.setAppBadge` does; `0` or `nil` takes it off. It returns whether the system shows one.

Each platform shows them its own way, and needs the app to say who it is:

| | Notifications | Badge |
| --- | --- | --- |
| macOS | The Notification Center, for an app run from its bundle (an `Info.plist` with a `CFBundleIdentifier`). The first one asks the person whether the app may notify; the answer is the system's to keep, changed in System Settings › Notifications. A binary run outside a bundle (`cargo run`) gets `"unsupported"`. | The Dock tile's label. |
| Windows | A toast, for the app's AppUserModelID: its `application_id` (`Application::application_id`, `zgx.json`'s `application_id`). Without one, `"unsupported"`. The first notification sets it as the process's AppUserModelID and registers it for the user, as an unpackaged app's toasts need: the key `HKEY_CURRENT_USER\Software\Classes\AppUserModelId\<application_id>` with a `DisplayName` value, the executable's name, which the toast shows as its sender. Nothing else is written, and nothing needs administrator rights. | An overlay on the taskbar button (`ITaskbarList3::SetOverlayIcon`): a red disc with the count (`9+` past 99), a plain disc for text, described to screen readers as "3 unread" (or the text). |
| Linux | The desktop's notification server (`org.freedesktop.Notifications` on the session bus); none running gets `"unsupported"`. | The count docks read from a launcher entry (Dash to Dock, KDE's task manager, Plank), matched to the app's desktop file (`Application::desktop_id`, else `application_id`). |

A plugin can do neither: they are the app's.

```lua
local unread = ui.state("unread", 0)
local function arrived(from: string, text: string)
	if ui.window.active:peek() then
		return
	end
	unread:set(unread:peek() + 1)
	ui.badge(unread:peek())
	ui.notify({ title = from, body = text, tag = from }):after(nil, function(err: UiError)
		print(`no notification: {err}`)
	end)
end
ui.effect(function()
	if ui.window.active:get() then
		unread:set(0)
		ui.badge(0)
	end
end)
return ui.button {
	"Pretend a message",
	on_click = function()
		arrived("Ada", "Lunch?")
	end,
}
```

### Native menus

```luau
ui.native_menu(menu: NativeMenu) -> Promise<string?>?
```

`ui.native_menu` shows a menu the system draws and tracks itself: on macOS an `NSMenu`, with the system's look, its keys (arrows, typing an item's name, Escape), VoiceOver, and room past the window's edges. The menu is data: items, and where it opens. It holds no handlers. The promise settles with the `id` of the item chosen, or with nil if the menu closed with none.

It returns nil at once, with no promise, where the system shows no such menu: on Windows and Linux, headless, off-screen, and in a plugin. Draw `ui.menu` there, or return a `context_menu`'s items:

```lua
local chosen = ui.state("chosen", "nothing yet")
local function pick(id: string, label: string): Node
	return ui.menu_item { label, on_click = ui.set(chosen, id) }
end
return ui.div {
	p = 24,
	context_menu = function(e: PointerEvent)
		local menu = ui.native_menu {
			items = {
				{ id = "rename", label = "Rename", shortcut = "F2" },
				{ id = "pin", label = "Pinned", checked = true },
				{ separator = true },
				{ label = "Move to", submenu = { { id = "inbox", label = "Inbox" }, { id = "archive", label = "Archive" } } },
				{ id = "delete", label = "Delete", shortcut = "cmd+backspace", image = "trash", destructive = true },
			},
			at = { x = e.x, y = e.y },
		}
		if not menu then
			return { pick("rename", "Rename"), pick("delete", "Delete") }
		end
		menu:after(function(id: string?)
			chosen:set(id or "nothing")
		end)
		return nil
	end,
	ui.text { "Right click: chose {chosen}" },
}
```

| Item field | Type | What it does |
| --- | --- | --- |
| `id` | `string` | what the promise settles with when the item is chosen. No two items of a menu share one, its submenus' included |
| `label` | `string` | its text |
| `disabled` | `boolean?` | shown, not chosen |
| `checked` | `boolean?` | a check mark before it |
| `shortcut` | `string?` | keys shown beside it, as `cmd+shift+k`. They choose it while the menu is open; the menu binds nothing once it has closed |
| `image` | `string?` | a system symbol before its text, by name (an SF Symbol: `"trash"`). One the system lacks shows none |
| `destructive` | `boolean?` | shown in the system's red |
| `badge` | `number \| string?` | a count (a whole number from zero) or a few words at its trailing edge, as Mail's unread counts (macOS 14's `NSMenuItemBadge`; an older system shows none) |
| `submenu` | `{ NativeMenuItem }?` | the item opens these and has no `id` |
| `separator` | `boolean?` | a rule; no other field |
| `header` | `string?` | a group's title, not chosen; no other field |

A menu opens `at = { x, y }`, its top left corner at that point of the window (a pointer event's `x` and `y`), or `over = rect` with `selected = id`, as a pop-up button's menu opens: over the control whose rectangle `rect` is (`ui.window_rect(el)`), at least as wide, the `selected` item's row centred on it (the first item that can be chosen where none is). Both are in the window's points, at any zoom.

One menu shows at a time: asked for while one is open, `ui.native_menu` returns a promise of nil. The window goes on drawing under an open menu, and its timers and tasks run. A pointer press that opened the menu ends as it opens, since the system takes the release.

## Native controls

```luau
ui.native_control(props: NativeControlProps) -> Node?
```

`ui.native_control` is one of the system's own controls, laid out as a node: on macOS AppKit's switch, checkbox, radio button, segmented control, slider, stepper or glass button (`NSSwitch`, `NSButton`, `NSSegmentedControl`, `NSSlider`, `NSStepper`), which the system draws and tracks, Liquid Glass on macOS 26. `kind` says which.

It returns nil where nothing shows the system's controls: on Windows and Linux, and headless. Draw the control there. It leaves its table as it was, so the same props can describe both:

```lua
local wifi = ui.state("wifi", true)
return ui.native_control { kind = "switch", label = "Wi-Fi", value = wifi }
	or ui.checkbox { label = "Wi-Fi", value = wifi }
```

| Option | Type | Default | Kinds | |
| --- | --- | --- | --- | --- |
| `kind` | `"switch"`, `"checkbox"`, `"radio"`, `"segmented"`, `"slider"`, `"stepper"`, `"button"` | required | | which control (read once) |
| `value` | a state, a function or a value | required | all but `button` | what it shows: a boolean (`switch`, `checkbox`, `radio`), the chosen segment counted from 1 (`segmented`, anything else for none), or a number (`slider`, `stepper`, held within `min` and `max`) |
| `on_change` | `(value) -> ()` | none | all | what the user gave it: `true` or `false`, the segment's number, the number. A radio button only turns on; a button's is told nothing |
| `on_click` | `() -> ()` | none | `button` | a press |
| `enabled` | `boolean`, state or function | `true` | all | whether the user may change it. `disabled = true` (or a state or function) says the opposite, as on any node |
| `size` | `"mini"`, `"small"`, `"regular"`, `"large"` | `"regular"` | all | the system's control size |
| `tint` | a color, token, state or function | the system's accent | `slider`, `segmented`, `button` | a slider's filled track, the chosen segment, a button's glass. AppKit gives a switch, a checkbox, a radio button and a stepper no tint: they follow the accent colour of System Settings |
| `label` | `string`, state or function | none | all | its name to assistive technology. A checkbox, a radio button and a button draw it as their title |
| `label_hidden` | `boolean` | `false` | `checkbox`, `radio`, `button` | the `label` names it and isn't drawn: its box alone, or a button's `symbol` alone (which it then needs) |
| `mixed` | `boolean`, state or function | `false` | `checkbox` | neither on nor off while true (a dash); a click then checks it (`on_change(true)`) |
| `segments` | `{ string \| { label, symbol, label_hidden } }` | required | `segmented` | its segments, in order (read once): a title, or a table with a `label`, a `symbol` or both. `label_hidden = true` shows the symbol alone, the label still its name |
| `min`, `max` | `number` | `0` and `1` (`slider`), `0` and `100` (`stepper`) | `slider`, `stepper` | its ends, `min < max` |
| `step` | `number` | `1` | `stepper` | what an arrow steps it by |
| `ticks` | `number` | none | `slider` | how many tick marks its track shows, its ends included: two or more |
| `snap` | `boolean` | `false` | `slider` | its knob stops only at the `ticks` |
| `symbol` | `string`, state or function | none | `button` | a system symbol beside its title, by name (an SF Symbol: `"arrow.clockwise"`). One the system lacks shows none |
| `style` | `"glass"`, `"prominent"` | `"glass"` | `button` | clear glass, or glass in the accent colour (or `tint`): the one to press. Before macOS 26 a button has the system's push bezel |

The rest of its table is a box's props (`id`, `w`, `h`, margins, `grow`, `opacity`...). A kind given another's option is refused with an error that says which (``a switch takes no `ticks` ``), on every platform: a mistake doesn't wait for a Mac.

**Its value, both ways.** A writable state is followed and written: the user's change sets it, then `on_change` hears it, in one batch. A function, a state the script may only read, or a plain value is shown and never written: the user's change goes to `on_change`, and the control goes back to what it showed unless that changed what the function reads (a controlled input, as `ui.input`'s). A change the app makes isn't told to `on_change`, and one the user makes isn't put back in the view that made it: a slider doesn't stutter under the pointer.

**Its size.** Without `w` or `h` it has the control's own size for its kind, `size`, title and segments (a regular switch on macOS 26 is 54 by 24 points). A slider has no width of its own and gets 100 points. Given a size, a slider, a segmented control and a button fill the box's width; the others keep their own at its leading edge, and each is centred in the height. It is cut to its box and 8 points around it (a knob's shadow), inside whatever clips its node: it scrolls, fades (`opacity`) and zooms with the window as the rest does.

**The keyboard and assistive technology.** The system's view takes the pointer and nothing else: its node is the control to the keyboard and to VoiceOver, so each is read once. Tab reaches it; Space toggles a switch, a checkbox or a radio button and presses a button (Enter too); the arrows, Page Up and Down, Home and End move a slider and a stepper; a segmented control is one Tab stop whose arrows choose among its segments. Assistive technology hears a switch, a checkbox, a radio button, a radio group of its segments, a slider, a spin button or a button, its `label`, its value and whether it is disabled, and presses, sets and steps it.

Where it can't go:

- A popup (a popover's panel, a menu's) is a window of its own on macOS, which shows no native views: a control in one draws nothing, though its node is there for the keyboard and assistive technology. Draw the control in those.
- A window drawn in software shows none either.
- Over the control the pointer is the system's: the node's own pointer handlers and its `tooltip` hear nothing there, as over a web view.
- It lies between zgx's base and overlay planes, as a web view does ([native surfaces](../native-surfaces.md)): what zgx draws over its box shows over it and takes the pointer.

[`native_controls`](../../crates/zgx-script/examples/native_controls/app.luau) shows one of each bound to a state. In Rust, `zgx::native_control::native_control(control, on_event)` with a `NativeControl` (a `ControlKind`, `enabled`, a `ControlSize`, a `tint`) and a `ControlEvent` back; `zgx::native_control::hosted(&runtime)` says whether anything shows them.

## Example

```lua
local url = ui.state("url", "https://example.com")
local web = ui.web("docs", { profile = "ephemeral" })
local term = ui.term("main", {
	on_title = function(title)
		print("terminal:", title)
	end,
})

ui.command {
	id = "reload",
	title = "Reload Page",
	menu = "View",
	key = "cmd+r",
	run = function()
		web:reload()
	end,
}
ui.command { menu = "View", separator = true }
ui.command {
	id = "clear",
	title = "Clear Terminal",
	menu = "View",
	key = "cmd+k",
	run = function()
		term:binding("clear_screen")
	end,
}

return ui.row {
	w_full = true,
	h_full = true,
	p = 8,
	gap = 8,
	items = "stretch",
	ui.column {
		grow = 1,
		gap = 6,
		ui.row {
			gap = 6,
			items = "center",
			ui.button {
				disabled = function()
					return not web.can_go_back
				end,
				on_click = function()
					web:back()
				end,
				"Back",
			},
			ui.text {
				function()
					return if web.loading then "Loading…" else web.title
				end,
				truncate = true,
				shrink = 1,
				min_w = 0,
			},
		},
		ui.webview {
			web = web,
			src = url,
			grow = 1,
			rounded = 10,
			on_navigate = function(e)
				print(e.kind, e.url)
			end,
		},
	},
	ui.terminal { term = term, grow = 1, rounded = 10 },
}
```

## Gotchas

- `ui.term(id)` without options only looks a session up, keeping its handlers; with options it replaces them with this run's. Either starts one, with default options, when `id` has none (or its session closed). Give the options wherever the session may start.
- Sessions outlive reloads and the nodes that show them: a reload keeps every shell running, and moving the `terminal` node (another split, another tab) moves the terminal with its process. End one with `term:close()`, usually from `on_close`.
- `ui.term` rejects an unknown option. The `on_*` options are a session's events, not a node's: give them to `ui.term`, not `ui.terminal`.
- A page from `ui.web(id)` is kept until `web:close()`; `ui.web(opts)` and a `webview` without `web` make a page for the run (a reload makes a new one).
- Over a page or a Ghostty terminal that takes input, zgx's nodes hear no pointer moves (they had their leave): follow `web.pointer` or `term.pointer` instead (an engine-drawn terminal reports `pointer` too).
- The engine-drawn terminal's fidelity, keys and limits (the kitty keyboard and graphics protocols and sixel images included) are in [native surfaces](../native-surfaces.md#terminals). The terminal reads its own keyboard, IME and mouse; app shortcuts reach the app through its commands, whose keys work wherever focus is.
- Terminals hand the right clicks their program does not use to the node, so a `context_menu` on the `terminal` node opens over it.
- Each successful load declares its commands afresh, replacing the last; a failed reload keeps them. Declaring an id twice in one run is an error.
- `on_message` and `eval` get the page's JSON as Luau data, typed `any`: check its shape before using it.
