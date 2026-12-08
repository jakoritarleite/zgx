//! `ui.native_menu`: a menu described as data reaches the platform the
//! window provides (here a fake, as a desktop window provides macOS's) and
//! the script hears the id of the item chosen.
mod common;
use common::Harness;
use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
use zgx::{
    input::{Key, Modifiers},
    platform::{
        FilePicker, MenuBadge, MenuEntry, MenuItem, MenuPlacement, Pending, Platform,
        PlatformService, PopUpMenu,
    },
};
use zgx_script::ScriptHost;

/// A platform that shows native menus: it keeps the menu it was asked to
/// show and answers as if `chooses` were chosen (none: it closed).
struct Menus {
    shown: RefCell<Vec<PopUpMenu>>,
    chooses: Option<&'static str>,
}
/// A platform that shows no native menu, as any but macOS's.
struct NoMenus;
macro_rules! the_rest {
    () => {
        fn clipboard_text(&self) -> Option<String> {
            None
        }
        fn set_clipboard_text(&self, _: String) -> bool {
            false
        }
        fn open_files(&self, _: FilePicker) -> Pending<Result<Vec<PathBuf>, String>> {
            Box::pin(async { Ok(Vec::new()) })
        }
        fn save_file(&self, _: FilePicker) -> Pending<Result<Option<PathBuf>, String>> {
            Box::pin(async { Ok(None) })
        }
    };
}
impl Platform for Menus {
    the_rest!();
    fn pop_up_menu(&self, menu: PopUpMenu) -> Option<Pending<Option<String>>> {
        self.shown.borrow_mut().push(menu);
        let chosen = self.chooses.map(str::to_owned);
        Some(Box::pin(async move { chosen }))
    }
}
impl Platform for NoMenus {
    the_rest!();
}

const APP: &str = r#"
local shown = ui.state("shown", "")
local function ask(menu)
    local fine, answer = pcall(ui.native_menu, menu)
    if not fine then
        -- Its first line: the traceback under it would push the buttons
        -- out of the window.
        shown:set(`refused: {string.match(tostring(answer), "[^\n]*")}`)
    elseif answer == nil then
        shown:set("drawn")
    else
        answer:after(function(id) shown:set(`chose {tostring(id)}`) end)
    end
end
local row = {
    { header = "Session" },
    { id = "rename", label = "Rename", shortcut = "F2", badge = 3 },
    { id = "pin", label = "Pinned", checked = true, disabled = true, badge = "New", subtitle = "Kept at the top" },
    { separator = true },
    { label = "Move to", image = "folder", submenu = { { id = "a", label = "Folder A" } } },
    { id = "delete", label = "Delete", shortcut = "cmd+backspace", image = "trash", destructive = true },
}
local function button(id, menu)
    return ui.button { id = id, w = 40, h = 20, id, on_click = function() ask(menu) end }
end
return ui.column {
    ui.text { id = "label", function() return shown:get() end },
    button("at", { items = row, at = { x = 12, y = 34 } }),
    button("over", { items = row, over = { x = 1, y = 2, width = 30, height = 4 }, selected = "rename" }),
    button("empty", { items = {}, at = { x = 0, y = 0 } }),
    button("nowhere", { items = row }),
    button("twice", { items = row, at = { x = 0, y = 0 }, over = { x = 0, y = 0, width = 1, height = 1 } }),
    button("unnamed", { items = { { label = "No id" } }, at = { x = 0, y = 0 } }),
    button("shared", { items = { { id = "a", label = "One" }, { label = "More", submenu = { { id = "a", label = "Two" } } } }, at = { x = 0, y = 0 } }),
    button("keys", { items = { { id = "a", label = "One", shortcut = "hyper+k" } }, at = { x = 0, y = 0 } }),
    button("stray", { items = row, over = { x = 0, y = 0, width = 1, height = 1 }, selected = "a" }),
    button("half", { items = { { id = "a", label = "One", badge = 1.5 } }, at = { x = 0, y = 0 } }),
    button("flag", { items = { { id = "a", label = "One", badge = true } }, at = { x = 0, y = 0 } }),
}
"#;

fn app(platform: Rc<dyn Platform>) -> Harness {
    Harness::wrapped(
        |runtime| ScriptHost::inline(runtime, "app", APP),
        move |view| zgx::compose::provide(PlatformService(platform), view),
    )
}
fn wait_for(h: &mut Harness, text: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        h.settle();
        h.ui.prepare_frame();
        if h.text("label").contains(text) {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!(
        "label reads {:?}, without {text:?} ({:?})",
        h.text("label"),
        h.host.error().get()
    );
}

fn row() -> Vec<MenuEntry> {
    let item = |id: &str, label: &str| MenuItem {
        id: id.into(),
        label: label.into(),
        enabled: true,
        checked: false,
        shortcut: None,
        image: None,
        destructive: false,
        badge: None,
        subtitle: None,
    };
    vec![
        MenuEntry::Header("Session".into()),
        MenuEntry::Item(MenuItem {
            shortcut: Some((Key::Function(2), Modifiers::default())),
            badge: Some(MenuBadge::Count(3)),
            ..item("rename", "Rename")
        }),
        MenuEntry::Item(MenuItem {
            enabled: false,
            checked: true,
            badge: Some(MenuBadge::Text("New".into())),
            subtitle: Some("Kept at the top".into()),
            ..item("pin", "Pinned")
        }),
        MenuEntry::Separator,
        MenuEntry::Submenu {
            label: "Move to".into(),
            image: Some("folder".into()),
            enabled: true,
            entries: vec![MenuEntry::Item(item("a", "Folder A"))],
        },
        MenuEntry::Item(MenuItem {
            shortcut: Some((
                Key::Backspace,
                Modifiers {
                    meta: cfg!(target_os = "macos"),
                    control: !cfg!(target_os = "macos"),
                    ..Modifiers::default()
                },
            )),
            image: Some("trash".into()),
            destructive: true,
            ..item("delete", "Delete")
        }),
    ]
}

#[test]
fn a_menu_reaches_the_platform_as_data_and_the_script_hears_what_was_chosen() {
    let menus = Rc::new(Menus {
        shown: RefCell::default(),
        chooses: Some("delete"),
    });
    let mut h = app(menus.clone());
    h.click("at");
    wait_for(&mut h, "chose delete");
    h.click("over");
    wait_for(&mut h, "chose delete");
    assert_eq!(
        *menus.shown.borrow(),
        [
            PopUpMenu {
                entries: row(),
                placement: MenuPlacement::At { x: 12., y: 34. },
            },
            PopUpMenu {
                entries: row(),
                placement: MenuPlacement::Over {
                    control: zgx::scene::Rect::new(1., 2., 30., 4.),
                    selected: Some("rename".into()),
                },
            },
        ]
    );
}

#[test]
fn a_menu_closed_with_nothing_chosen_answers_nil() {
    let mut h = app(Rc::new(Menus {
        shown: RefCell::default(),
        chooses: None,
    }));
    h.click("at");
    wait_for(&mut h, "chose nil");
}

/// No promise, so a script knows at once to draw its own menu.
#[test]
fn a_platform_without_native_menus_answers_nil_at_once() {
    let mut h = app(Rc::new(NoMenus));
    h.click("at");
    wait_for(&mut h, "drawn");
}

#[test]
fn a_menu_that_names_nothing_to_show_or_choose_is_refused() {
    let menus = Rc::new(Menus {
        shown: RefCell::default(),
        chooses: Some("a"),
    });
    let mut h = app(menus.clone());
    for (button, why) in [
        ("empty", "`items` is empty"),
        ("nowhere", "give one"),
        ("twice", "give one"),
        ("unnamed", "item `No id` needs an `id`"),
        ("shared", "two items have the id `a`"),
        (
            "keys",
            "item `One`'s shortcut `hyper+k`: unknown modifier `hyper`",
        ),
        (
            "stray",
            "`selected` is `a`, which no item of `items` has as its id",
        ),
        (
            "half",
            "item `One`'s badge counts in whole numbers from zero, not 1.5",
        ),
        (
            "flag",
            "item `One`'s badge is a count or a string, not boolean",
        ),
    ] {
        h.click(button);
        wait_for(&mut h, why);
    }
    assert!(menus.shown.borrow().is_empty(), "none reached the platform");
}

/// The app's own: a plugin draws its menus.
#[test]
fn a_plugin_is_shown_no_native_menu() {
    const PLUGIN: &str = r#"
local said = ui.state("said", "")
ui.contribute("bar", ui.column {
    ui.text { id = "said", function() return said:get() end },
    ui.button { id = "theirs", w = 40, h = 20, "m", on_click = function()
        local menu = ui.native_menu { items = { { id = "a", label = "One" } }, at = { x = 0, y = 0 } }
        said:set(if menu == nil then "drawn" else "native")
    end },
})
"#;
    let menus = Rc::new(Menus {
        shown: RefCell::default(),
        chooses: Some("a"),
    });
    let platform = menus.clone();
    let mut h = Harness::wrapped(
        |runtime| {
            ScriptHost::inline(runtime, "app", r#"return ui.column { ui.slot("bar") }"#)
                .plugin("menu.luau", PLUGIN)
        },
        move |view| zgx::compose::provide(PlatformService(platform), view),
    );
    h.click("theirs");
    assert_eq!(h.text("said"), "drawn");
    assert!(menus.shown.borrow().is_empty(), "none reached the platform");
}
