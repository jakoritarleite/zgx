//! A menu the system shows and tracks (`Platform::pop_up_menu`): an `NSMenu`
//! popped up over the window's view, at a point (a context menu) or over a
//! control (a pop-up button's).
//!
//! AppKit tracks a menu in a run loop of its own, nested in the main one,
//! and returns once it has closed. winit hands the app no event while it
//! is handling one, so a menu popped up from inside an event would hold
//! every frame, timer and wake until it closed. This one pops up from the
//! run loop, between winit's events: the window draws on under it, as it
//! does under the menu bar's menus.
use objc2::{
    AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject, NSObjectProtocol},
    sel,
};
use objc2_app_kit::{
    NSColor, NSControlStateValueOn, NSEventModifierFlags, NSFont, NSFontAttributeName,
    NSForegroundColorAttributeName, NSImage, NSMenu, NSMenuItem, NSMenuItemBadge, NSView,
};
use objc2_foundation::{NSArray, NSAttributedString, NSDictionary, NSPoint, NSString};
use std::cell::Cell;
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};
use zgx::{
    input::{Key, Modifiers},
    platform::{MenuBadge, MenuEntry, MenuItem, MenuPlacement, PopUpMenu},
};

/// A menu to pop up, and who hears the id of the item chosen. Dropped
/// unsent, `chosen` says the menu closed with none.
pub(crate) struct Request {
    pub(crate) menu: PopUpMenu,
    pub(crate) chosen: zgx::task::LatestSender<String>,
}
impl std::fmt::Debug for Request {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Request")
            .field("menu", &self.menu)
            .finish_non_exhaustive()
    }
}

thread_local! {
    /// Whether a menu waits to pop up or is tracked: one at a time.
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

define_class!(
    // SAFETY: an NSObject subclass, main-thread only (a menu sends its
    // items' action on the thread that tracks it), with nothing to clean up
    // beyond its ivar; `chose:` takes the item chosen.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ZgxPopUpMenuTarget"]
    #[ivars = Cell<Option<isize>>]
    struct Target;
    unsafe impl NSObjectProtocol for Target {}
    impl Target {
        #[unsafe(method(chose:))]
        fn chose(&self, item: &NSMenuItem) {
            self.ivars().set(Some(item.tag()));
        }
    }
);

/// Pop `request`'s menu up over `window`'s view (winit's: flipped, its
/// points `zoom` of the window's) once the run loop is between events, and
/// call `closed` when its tracking ends. A menu asked for while another
/// waits or is tracked is dropped, its answer none.
pub(crate) fn pop_up(
    window: &Window,
    zoom: f64,
    request: Request,
    closed: impl FnOnce() + 'static,
) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: winit's content view, alive while its window is (borrowed
    // here) and retained for the menu's tracking; winit hands out an AppKit
    // handle only on the main thread.
    let Some(view) = (unsafe { Retained::<NSView>::retain(handle.ns_view.as_ptr().cast()) }) else {
        return;
    };
    if BUSY.replace(true) {
        return;
    }
    let Request { menu, chosen } = request;
    let target = Target::alloc(mtm).set_ivars(Cell::new(None));
    // SAFETY: NSObject's `init`, on a fresh allocation with its ivar set.
    let target: Retained<Target> = unsafe { msg_send![super(target), init] };
    let mut ids = Vec::new();
    let native = build(&menu.entries, &target, &mut ids, mtm);
    let (over, at) = match &menu.placement {
        MenuPlacement::At { x, y } => (None, NSPoint::new(*x as f64 * zoom, *y as f64 * zoom)),
        MenuPlacement::Over { control, selected } => {
            native.setMinimumWidth(control.width as f64 * zoom);
            let is = |entry: &MenuEntry, wanted: &dyn Fn(&MenuItem) -> bool| matches!(entry, MenuEntry::Item(item) if wanted(item));
            // `build` makes an item of each entry, in order.
            let index = menu
                .entries
                .iter()
                .position(|entry| is(entry, &|item| selected.as_deref() == Some(&*item.id)))
                .or_else(|| {
                    menu.entries
                        .iter()
                        .position(|entry| is(entry, &|item| item.enabled))
                });
            let item = index.and_then(|index| native.itemAtIndex(index as isize));
            // The item's row centred on the control, their left edges together.
            let top =
                control.y as f64 * zoom + (control.height as f64 * zoom - row_height(mtm)) / 2.;
            (item, NSPoint::new(control.x as f64 * zoom, top))
        }
    };
    let tracked = Cell::new(Some((view, native, over, target, ids, chosen, closed)));
    let block = block2::RcBlock::new(move || {
        let Some((view, native, over, target, ids, chosen, closed)) = tracked.take() else {
            return;
        };
        // Still in a window: one closed since has nothing to pop up over.
        if view.window().is_some() {
            native.popUpMenuPositioningItem_atLocation_inView(over.as_deref(), at, Some(&view));
            // AppKit sent the chosen item's action before it returned.
            if let Some(id) = target.ivars().take().and_then(|tag| ids.get(tag as usize)) {
                chosen.send(id.clone());
            }
        }
        BUSY.set(false);
        closed();
    });
    // The default mode alone: not inside another menu's tracking, a live
    // resize or a modal panel.
    let modes = NSArray::from_retained_slice(&[NSString::from_str("kCFRunLoopDefaultMode")]);
    // SAFETY: NSRunLoop's +mainRunLoop and -performInModes:block: (macOS
    // 10.12), with an array of mode names and a block it copies.
    unsafe {
        let run_loop: Retained<AnyObject> = msg_send![objc2::class!(NSRunLoop), mainRunLoop];
        let _: () = msg_send![&*run_loop, performInModes: &*modes, block: &*block];
    }
}

/// `entries` as an `NSMenu`, an item for each in order. An item to choose
/// sends `target` its action, tagged with its id's place in `ids`.
fn build(
    entries: &[MenuEntry],
    target: &Target,
    ids: &mut Vec<String>,
    mtm: MainThreadMarker,
) -> Retained<NSMenu> {
    let menu = NSMenu::new(mtm);
    // Each item enabled as its entry says, not as the responder chain
    // answers for its action.
    menu.setAutoenablesItems(false);
    for entry in entries {
        let item = match entry {
            MenuEntry::Separator => NSMenuItem::separatorItem(mtm),
            MenuEntry::Header(title) => header(title, mtm),
            MenuEntry::Submenu {
                label,
                image,
                enabled,
                entries,
            } => {
                let item = NSMenuItem::new(mtm);
                item.setTitle(&NSString::from_str(label));
                item.setEnabled(*enabled);
                item.setImage(image.as_deref().and_then(symbol).as_deref());
                item.setSubmenu(Some(&build(entries, target, ids, mtm)));
                item
            }
            MenuEntry::Item(entry) => {
                let item = choice(entry, mtm);
                item.setTag(ids.len() as isize);
                ids.push(entry.id.clone());
                // SAFETY: an item does not retain its target, so this one
                // holds `target` as its represented object too: it lives
                // as long as any item does (an assistive client can keep
                // one past the menu's closing, and press it). Its `chose:`
                // takes the item.
                unsafe {
                    item.setRepresentedObject(Some(target));
                    item.setTarget(Some(target));
                    item.setAction(Some(sel!(chose:)));
                }
                item
            }
        };
        menu.addItem(&item);
    }
    menu
}

/// An item to choose, as `entry` describes it.
fn choice(entry: &MenuItem, mtm: MainThreadMarker) -> Retained<NSMenuItem> {
    let item = NSMenuItem::new(mtm);
    item.setTitle(&NSString::from_str(&entry.label));
    item.setEnabled(entry.enabled);
    if entry.checked {
        item.setState(NSControlStateValueOn);
    }
    if let Some((key, modifiers)) = &entry.shortcut
        && let Some(equivalent) = key_equivalent(key)
    {
        item.setKeyEquivalent(&NSString::from_str(&equivalent));
        // Set even when empty: an item's mask is Command until told.
        item.setKeyEquivalentModifierMask(modifier_mask(*modifiers));
    }
    item.setImage(entry.image.as_deref().and_then(symbol).as_deref());
    if entry.destructive {
        item.setAttributedTitle(Some(&destructive(&entry.label)));
    }
    // macOS 14's.
    if let Some(badge) = &entry.badge
        && item.respondsToSelector(sel!(setBadge:))
    {
        let badge = match badge {
            MenuBadge::Count(count) => {
                NSMenuItemBadge::initWithCount(NSMenuItemBadge::alloc(), *count as isize)
            }
            MenuBadge::Text(text) => {
                NSMenuItemBadge::initWithString(NSMenuItemBadge::alloc(), &NSString::from_str(text))
            }
        };
        item.setBadge(Some(&badge));
    }
    // macOS 14's.
    if let Some(subtitle) = &entry.subtitle
        && item.respondsToSelector(sel!(setSubtitle:))
    {
        item.setSubtitle(Some(&NSString::from_str(subtitle)));
    }
    item
}

/// A group's title: macOS 14's section header, a disabled item before it.
fn header(title: &str, mtm: MainThreadMarker) -> Retained<NSMenuItem> {
    let title = NSString::from_str(title);
    if NSMenuItem::class()
        .metaclass()
        .responds_to(sel!(sectionHeaderWithTitle:))
    {
        return NSMenuItem::sectionHeaderWithTitle(&title, mtm);
    }
    let item = NSMenuItem::new(mtm);
    item.setTitle(&title);
    item.setEnabled(false);
    item
}

/// The system symbol `name` (an SF Symbol), if the system has it.
pub(crate) fn symbol(name: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)
}

/// `label` in the system's red, in the menu's font. AppKit has no
/// destructive menu item: this is what apps draw for one.
fn destructive(label: &str) -> Retained<NSAttributedString> {
    let (color, font) = (NSColor::systemRedColor(), NSFont::menuFontOfSize(0.));
    // SAFETY: static AppKit string constants.
    let keys = unsafe { [NSForegroundColorAttributeName, NSFontAttributeName] };
    let attributes: Retained<NSDictionary<NSString, AnyObject>> =
        NSDictionary::from_slices(&keys, &[&*color as &AnyObject, &*font as &AnyObject]);
    // SAFETY: an attributed string of `label` with a colour and a font.
    unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(label),
            Some(&attributes),
        )
    }
}

/// The height of an item's row as AppKit lays menus out now: what a menu
/// of two items is taller than a menu of one by.
fn row_height(mtm: MainThreadMarker) -> f64 {
    let tall = |items: usize| {
        let menu = NSMenu::new(mtm);
        for _ in 0..items {
            let item = NSMenuItem::new(mtm);
            item.setTitle(&NSString::from_str("M"));
            menu.addItem(&item);
        }
        menu.size().height
    };
    tall(2) - tall(1)
}

/// `key` as a menu item's key equivalent; none for a key AppKit shows none
/// for.
fn key_equivalent(key: &Key) -> Option<String> {
    // AppKit's function-key characters (NSUpArrowFunctionKey and after).
    let function = |code: u32| char::from_u32(code).map(String::from);
    match key {
        Key::Character(text) => Some(text.to_lowercase()),
        Key::Enter => Some("\r".into()),
        Key::Tab => Some("\t".into()),
        Key::Space => Some(" ".into()),
        Key::Escape => Some("\u{1b}".into()),
        Key::Backspace => Some("\u{8}".into()),
        Key::Delete => Some("\u{7f}".into()),
        Key::ArrowUp => function(0xF700),
        Key::ArrowDown => function(0xF701),
        Key::ArrowLeft => function(0xF702),
        Key::ArrowRight => function(0xF703),
        Key::Function(n @ 1..=35) => function(0xF704 + u32::from(*n) - 1),
        Key::Insert => function(0xF727),
        Key::Home => function(0xF729),
        Key::End => function(0xF72B),
        Key::PageUp => function(0xF72C),
        Key::PageDown => function(0xF72D),
        Key::Function(_) | Key::ContextMenu => None,
    }
}

fn modifier_mask(modifiers: Modifiers) -> NSEventModifierFlags {
    let mut mask = NSEventModifierFlags::empty();
    mask.set(NSEventModifierFlags::Shift, modifiers.shift);
    mask.set(NSEventModifierFlags::Control, modifiers.control);
    mask.set(NSEventModifierFlags::Option, modifiers.alt);
    mask.set(NSEventModifierFlags::Command, modifiers.meta);
    mask
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys a menu shows: a character lower case (Shift is in the
    /// mask), a named key as AppKit's character for it.
    #[test]
    fn keys_become_key_equivalents() {
        assert_eq!(
            key_equivalent(&Key::Character("K".into())).as_deref(),
            Some("k")
        );
        assert_eq!(key_equivalent(&Key::Backspace).as_deref(), Some("\u{8}"));
        assert_eq!(
            key_equivalent(&Key::Function(2)).as_deref(),
            Some("\u{F705}")
        );
        assert_eq!(key_equivalent(&Key::ContextMenu), None);
        let mask = modifier_mask(Modifiers {
            shift: true,
            meta: true,
            ..Modifiers::default()
        });
        assert_eq!(
            mask,
            NSEventModifierFlags::Shift | NSEventModifierFlags::Command
        );
        assert!(modifier_mask(Modifiers::default()).is_empty());
    }
}
