//! `ui.native_menu`: a menu the system shows and tracks (macOS's `NSMenu`,
//! through `Platform::pop_up_menu`), described as data: no handlers, and
//! the script hears the id of the item chosen. Where the platform shows
//! none it answers `nil` at once, and the script draws its own.
use crate::{
    calls::{PromiseUd, pending, settle_with},
    io::SharedPlatform,
    value::Value,
};
use mlua::{Lua, Table};
use std::collections::HashSet;
use zgx::platform::{MenuBadge, MenuEntry, MenuItem, MenuPlacement, PopUpMenu};

/// Installs `ui.native_menu`, the app's own: a plugin's answers `nil`, and
/// it draws its menus.
pub(crate) fn install(lua: &Lua, ui: &Table, shared: SharedPlatform) -> mlua::Result<()> {
    let app = !crate::node::env(lua).is_ok_and(|env| matches!(*env.grants, crate::Grants::Only(_)));
    ui.set(
        "native_menu",
        lua.create_function(move |lua, menu: Table| {
            let menu = menu_of(&menu)?;
            let platform = app.then(|| shared.borrow().clone()).flatten();
            let Some(chosen) = platform.and_then(|platform| platform.0.pop_up_menu(menu)) else {
                return Ok(None);
            };
            let promise = pending(lua, "native_menu".into())?;
            settle_with(lua, &promise, crate::errors::Kind::Io, async move {
                Ok(chosen.await.map_or(Value::Nil, |id| Value::Str(id.into())))
            })?;
            Ok(Some(PromiseUd(promise)))
        })?,
    )
}

fn refused(why: impl std::fmt::Display) -> mlua::Error {
    mlua::Error::runtime(format!("ui.native_menu: {why}"))
}

/// `{ items, at = { x, y } }` or `{ items, over = { x, y, width, height },
/// selected? }` as the menu it describes.
fn menu_of(menu: &Table) -> mlua::Result<PopUpMenu> {
    let items = menu
        .get::<Option<Table>>("items")?
        .ok_or_else(|| refused("needs `items`"))?;
    let entries = entries_of(&items, &mut HashSet::new())?;
    if entries.is_empty() {
        return Err(refused("`items` is empty"));
    }
    let number = |of: &Table, name: &str| {
        of.get::<Option<f32>>(name)?
            .ok_or_else(|| refused(format_args!("a place needs a number `{name}`")))
    };
    let selected = menu.get::<Option<String>>("selected")?;
    let places = (
        menu.get::<Option<Table>>("at")?,
        menu.get::<Option<Table>>("over")?,
    );
    let placement = match places {
        (Some(at), None) if selected.is_none() => MenuPlacement::At {
            x: number(&at, "x")?,
            y: number(&at, "y")?,
        },
        (Some(_), None) => return Err(refused("`selected` goes with `over`")),
        (None, Some(over)) => {
            let top_level = |id: &str| {
                entries
                    .iter()
                    .any(|entry| matches!(entry, MenuEntry::Item(item) if item.id == id))
            };
            if let Some(id) = selected.as_deref().filter(|id| !top_level(id)) {
                return Err(refused(format_args!(
                    "`selected` is `{id}`, which no item of `items` has as its id"
                )));
            }
            MenuPlacement::Over {
                control: zgx::scene::Rect::new(
                    number(&over, "x")?,
                    number(&over, "y")?,
                    number(&over, "width")?,
                    number(&over, "height")?,
                ),
                selected,
            }
        }
        _ => {
            return Err(refused(
                "opens `at` a point or `over` a control's rectangle: give one",
            ));
        }
    };
    Ok(PopUpMenu { entries, placement })
}

/// A list of items as a menu's entries; `ids` holds every id met, which no
/// two items of a menu share (its submenus' too: one answer names one).
fn entries_of(items: &Table, ids: &mut HashSet<String>) -> mlua::Result<Vec<MenuEntry>> {
    items
        .sequence_values::<Table>()
        .map(|item| entry_of(&item?, ids))
        .collect()
}

fn entry_of(item: &Table, ids: &mut HashSet<String>) -> mlua::Result<MenuEntry> {
    let flag = |name: &str| {
        item.get::<Option<bool>>(name)
            .map(Option::unwrap_or_default)
    };
    if flag("separator")? {
        return Ok(MenuEntry::Separator);
    }
    if let Some(title) = item.get::<Option<String>>("header")? {
        return Ok(MenuEntry::Header(title));
    }
    let label = item.get::<Option<String>>("label")?.ok_or_else(|| {
        refused("an item needs a `label`, or is `separator = true` or a `header`")
    })?;
    let enabled = !flag("disabled")?;
    let image = item.get::<Option<String>>("image")?;
    if let Some(submenu) = item.get::<Option<Table>>("submenu")? {
        return Ok(MenuEntry::Submenu {
            label,
            image,
            enabled,
            entries: entries_of(&submenu, ids)?,
        });
    }
    let id = item
        .get::<Option<String>>("id")?
        .ok_or_else(|| refused(format_args!("item `{label}` needs an `id`")))?;
    if !ids.insert(id.clone()) {
        return Err(refused(format_args!("two items have the id `{id}`")));
    }
    let shortcut = item
        .get::<Option<String>>("shortcut")?
        .map(|keys| crate::driver::parse_keys(&keys))
        .transpose()
        .map_err(|why| refused(format_args!("item `{label}`'s shortcut {why}")))?;
    let count = |count: f64| match count >= 0. && count.fract() == 0. && count < 4294967296. {
        true => Ok(Some(MenuBadge::Count(count as u32))),
        false => Err(refused(format_args!(
            "item `{label}`'s badge counts in whole numbers from zero, not {count}"
        ))),
    };
    let badge = match item.get::<mlua::Value>("badge")? {
        mlua::Value::Nil => None,
        // An `i32` in the browser (Luau's integer on wasm32).
        #[allow(clippy::unnecessary_cast)]
        mlua::Value::Integer(n) => count(n as f64)?,
        mlua::Value::Number(n) => count(n)?,
        mlua::Value::String(text) => match text.as_bytes().is_empty() {
            true => None,
            false => Some(MenuBadge::Text(text.to_str()?.to_owned())),
        },
        other => {
            return Err(refused(format_args!(
                "item `{label}`'s badge is a count or a string, not {}",
                other.type_name()
            )));
        }
    };
    Ok(MenuEntry::Item(MenuItem {
        id,
        label,
        enabled,
        checked: flag("checked")?,
        shortcut,
        image,
        destructive: flag("destructive")?,
        badge,
        subtitle: item.get::<Option<String>>("subtitle")?.filter(|s| !s.is_empty()),
    }))
}
