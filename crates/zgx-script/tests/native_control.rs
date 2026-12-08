//! `ui.native_control`: one of the system's controls where something hosts
//! them (here a fake, as a desktop window hosts AppKit's on macOS) and
//! `nil` where nothing does; its value both ways.
mod common;
use common::Harness;
use std::{cell::RefCell, rc::Rc};
use zgx::{
    native_control::{
        ButtonStyle, CheckState, ControlEvent, ControlKind, ControlPane, ControlSize,
        NativeControl, Segment,
    },
    native_view::{NativeViews, deliver_posted},
    scene::Color,
};
use zgx_script::ScriptHost;

/// What a fake host was given: each control's pane as its node was built,
/// and what it was told to put in a view after.
#[derive(Default)]
struct Hosted {
    panes: RefCell<Vec<ControlPane>>,
    put: RefCell<Vec<NativeControl>>,
}
impl Hosted {
    fn pane(&self, at: usize) -> ControlPane {
        self.panes.borrow()[at].clone()
    }
    /// The user does `event` to the control at `at`, and the app hears.
    fn user(&self, at: usize, event: ControlEvent) {
        self.pane(at).acted(event);
        deliver_posted();
    }
    /// What was put in views since last asked.
    fn put(&self) -> Vec<ControlKind> {
        let put = std::mem::take(&mut *self.put.borrow_mut());
        put.into_iter().map(|control| control.kind).collect()
    }
}

/// `code` in a window whose host shows native controls.
fn hosting(code: &str) -> (Harness, Rc<Hosted>) {
    let hosted = Rc::new(Hosted::default());
    let natives = NativeViews::new();
    natives.set_supported(true);
    let given = hosted.clone();
    let h = Harness::wrapped(
        move |runtime| {
            zgx::native_control::host(runtime, move |pane| {
                given.panes.borrow_mut().push(pane.clone());
                let given = given.clone();
                pane.host(Rc::new(()), (40., 20.), move |_, wanted| {
                    given.put.borrow_mut().push(wanted.clone());
                    (40., 20.)
                });
            });
            ScriptHost::inline(runtime, "app", code)
        },
        move |view| zgx::compose::provide(natives, view),
    );
    (h, hosted)
}

const EVERY_KIND: &str = r##"
local on = ui.state("on", true)
local level = ui.state("level", 0.5)
local count = ui.state("count", 3)
local tab = ui.state("tab", 2)
local busy = ui.state("busy", true)
return ui.column {
    ui.native_control { kind = "switch", value = on, label = "Wi-Fi" },
    ui.native_control { kind = "checkbox", value = on, label = "Remember", size = "small" },
    ui.native_control { kind = "checkbox", value = false, mixed = true, label = "All" },
    ui.native_control { kind = "radio", value = function() return tab:get() == 2 end, label = "Second" },
    ui.native_control {
        kind = "segmented",
        value = tab,
        segments = { "One", { label = "Two", symbol = "star" }, { label = "Settings", symbol = "gear", label_hidden = true } },
        tint = "#ff8000",
    },
    ui.native_control { kind = "slider", value = level, min = 0, max = 2, ticks = 5, snap = true, enabled = false },
    ui.native_control { kind = "stepper", value = count, min = 1, max = 9, step = 2, disabled = busy, size = "mini" },
    ui.native_control { kind = "button", label = "Cancel", size = "large" },
    ui.native_control { kind = "button", label = "Save", symbol = "checkmark", style = "prominent" },
    ui.native_control { kind = "button", label = "Reload", symbol = "arrow.clockwise", label_hidden = true },
    ui.native_control { kind = "checkbox", value = on, label = "Select row", label_hidden = true },
}
"##;

#[test]
fn each_kind_reaches_its_host_as_the_control_its_props_describe() {
    let (_h, hosted) = hosting(EVERY_KIND);
    let control = |kind| NativeControl {
        kind,
        enabled: true,
        size: ControlSize::Regular,
        tint: None,
    };
    let shown: Vec<NativeControl> = (hosted.panes.borrow().iter())
        .map(ControlPane::control)
        .collect();
    assert_eq!(
        shown,
        [
            control(ControlKind::Switch { on: true }),
            NativeControl {
                size: ControlSize::Small,
                ..control(ControlKind::Checkbox {
                    state: CheckState::On,
                    label: "Remember".into(),
                })
            },
            control(ControlKind::Checkbox {
                state: CheckState::Mixed,
                label: "All".into(),
            }),
            control(ControlKind::Radio {
                on: true,
                label: "Second".into(),
            }),
            NativeControl {
                tint: Some(Color(0xff, 0x80, 0x00, 0xff)),
                ..control(ControlKind::Segmented {
                    segments: vec![
                        Segment {
                            label: "One".into(),
                            ..Segment::default()
                        },
                        Segment {
                            label: "Two".into(),
                            symbol: Some("star".into()),
                            label_hidden: false,
                        },
                        Segment {
                            label: "Settings".into(),
                            symbol: Some("gear".into()),
                            label_hidden: true,
                        },
                    ],
                    selected: Some(1),
                })
            },
            NativeControl {
                enabled: false,
                ..control(ControlKind::Slider {
                    value: 0.5,
                    min: 0.,
                    max: 2.,
                    ticks: Some(5),
                    snap: true,
                })
            },
            NativeControl {
                enabled: false,
                size: ControlSize::Mini,
                ..control(ControlKind::Stepper {
                    value: 3.,
                    min: 1.,
                    max: 9.,
                    step: 2.,
                })
            },
            NativeControl {
                size: ControlSize::Large,
                ..control(ControlKind::Button {
                    label: "Cancel".into(),
                    symbol: None,
                    style: ButtonStyle::Glass,
                })
            },
            control(ControlKind::Button {
                label: "Save".into(),
                symbol: Some("checkmark".into()),
                style: ButtonStyle::ProminentGlass,
            }),
            // Their labels hidden: no title to draw.
            control(ControlKind::Button {
                label: String::new(),
                symbol: Some("arrow.clockwise".into()),
                style: ButtonStyle::Glass,
            }),
            control(ControlKind::Checkbox {
                state: CheckState::On,
                label: String::new(),
            }),
        ]
    );
}

/// The script's table is its own after: what it draws instead reads it.
#[test]
fn where_nothing_hosts_them_every_kind_answers_nil_and_leaves_its_table_alone() {
    let mut h = Harness::inline(
        r##"
local on = ui.state("on", true)
local kinds = {
    { kind = "switch", value = on },
    { kind = "checkbox", value = on, mixed = false },
    { kind = "radio", value = on },
    { kind = "segmented", value = 1, segments = { "One", "Two" } },
    { kind = "slider", value = 0.5, ticks = 3, snap = true },
    { kind = "stepper", value = 2, step = 1 },
    { kind = "button", symbol = "gear", style = "prominent", on_click = function() end },
}
local said = {}
for _, props in kinds do
    props.label = "Named"
    props.tint = "#ff8000"
    props.disabled = true
    local node = ui.native_control(props)
    table.insert(said, `{props.kind}={tostring(node)},{props.label},{tostring(props.disabled)},{tostring(props.tint ~= nil)}`)
end
return ui.text { id = "said", table.concat(said, " ") }
"##,
    );
    assert_eq!(
        h.text("said"),
        "switch=nil,Named,true,true checkbox=nil,Named,true,true radio=nil,Named,true,true \
         segmented=nil,Named,true,true slider=nil,Named,true,true stepper=nil,Named,true,true \
         button=nil,Named,true,true"
    );
}

#[test]
fn a_state_is_followed_and_written_and_on_change_hears_what_the_user_did() {
    let (mut h, hosted) = hosting(
        r#"
local on = ui.state("on", false)
local tab = ui.state("tab", 1)
local level = ui.state("level", 0)
local heard = ui.state("heard", "")
local function hear(value) heard:set(`{heard:get()}{tostring(value)};`) end
return ui.column {
    ui.text { id = "state", function() return `{tostring(on:get())} {tab:get()} {level:get()}` end },
    ui.text { id = "heard", function() return heard:get() end },
    ui.button { id = "off", w = 40, h = 20, "off", on_click = function() on:set(false) end },
    ui.native_control { kind = "switch", value = on, on_change = hear },
    ui.native_control { kind = "segmented", value = tab, segments = { "One", "Two", "Three" }, on_change = hear },
    ui.native_control { kind = "slider", value = level, max = 10, on_change = hear },
}
"#,
    );
    hosted.user(0, ControlEvent::Toggled(true));
    hosted.user(1, ControlEvent::Selected(2));
    hosted.user(2, ControlEvent::Moved(7.5));
    assert_eq!(h.text("state"), "true 3 7.5");
    assert_eq!(h.text("heard"), "true;3;7.5;");
    assert_eq!(
        hosted.pane(0).control().kind,
        ControlKind::Switch { on: true }
    );
    // Its view shows that already: nothing is put back in it.
    assert_eq!(hosted.put(), []);
    h.click("off");
    assert_eq!(hosted.put(), [ControlKind::Switch { on: false }]);
    assert_eq!(
        h.text("heard"),
        "true;3;7.5;",
        "the app's change is not the user's"
    );
}

#[test]
fn a_function_is_shown_until_on_change_changes_what_it_reads() {
    let (mut h, hosted) = hosting(
        r#"
local on = ui.state("on", false)
local locked = ui.state("locked", false)
return ui.column {
    ui.text { id = "on", function() return tostring(on:get()) end },
    ui.button { id = "lock", w = 40, h = 20, "lock", on_click = function() locked:set(true) end },
    ui.native_control {
        kind = "switch",
        value = function() return on:get() end,
        on_change = function(value)
            if not locked:get() then on:set(value) end
        end,
    },
}
"#,
    );
    hosted.user(0, ControlEvent::Toggled(true));
    assert_eq!(h.text("on"), "true");
    assert_eq!(hosted.put(), []);
    h.click("lock");
    hosted.user(0, ControlEvent::Toggled(false));
    assert_eq!(h.text("on"), "true");
    // What the app didn't take up is undone in the view.
    assert_eq!(hosted.put(), [ControlKind::Switch { on: true }]);
}

/// The pointer goes to the system's view; the keyboard and assistive
/// technology press the node.
#[test]
fn a_press_of_its_node_turns_it_and_a_buttons_reaches_on_click() {
    let (mut h, hosted) = hosting(
        r#"
local on = ui.state("on", false)
local presses = ui.state("presses", 0)
return ui.column {
    ui.text { id = "said", function() return `{tostring(on:get())} {presses:get()}` end },
    ui.native_control { id = "switch", kind = "switch", value = on, label = "Wi-Fi" },
    ui.native_control {
        id = "save",
        kind = "button",
        label = "Save",
        on_click = function() presses:set(presses:get() + 1) end,
        on_change = function() presses:set(presses:get() + 10) end,
    },
    ui.native_control { kind = "button", label = "Reload", symbol = "arrow.clockwise", label_hidden = true },
}
"#,
    );
    h.click("switch");
    h.click("save");
    assert_eq!(h.text("said"), "true 11");
    // The system's button, pressed by the pointer.
    hosted.user(1, ControlEvent::Pressed);
    assert_eq!(h.text("said"), "true 22");
    assert!(h.find(r#"role:switch "Wi-Fi""#).is_some(), "{}", h.tree());
    assert!(h.find(r#"role:button "Save""#).is_some(), "{}", h.tree());
    // A hidden label names it still.
    assert!(h.find(r#"role:button "Reload""#).is_some(), "{}", h.tree());
}

#[test]
fn props_that_describe_no_control_are_refused() {
    const APP: &str = r#"
local on = ui.state("on", false)
local function why(props)
    local fine, answer = pcall(ui.native_control, props)
    return if fine then "made" else string.match(tostring(answer), "ui.native_control: ([^\n]*)") or tostring(answer)
end
local said = {
    why { value = on },
    why { kind = "toggle", value = on },
    why { kind = "switch" },
    why { kind = "switch", value = on, size = "huge" },
    why { kind = "switch", value = on, on_click = function() end },
    why { kind = "switch", value = on, ticks = 3 },
    why { kind = "switch", value = on, label_hidden = true },
    why { kind = "segmented", value = 1 },
    why { kind = "segmented", value = 1, segments = {} },
    why { kind = "segmented", value = 1, segments = { {} } },
    why { kind = "segmented", value = 1, segments = { { label = "One", label_hidden = true } } },
    why { kind = "slider", value = 1, min = 2, max = 2 },
    why { kind = "slider", value = 1, ticks = 1 },
    why { kind = "slider", value = 1, snap = true },
    why { kind = "slider", value = 1, step = 0.1 },
    why { kind = "stepper", value = 1, step = 0 },
    why { kind = "button", value = on },
    why { kind = "button", style = "plain" },
    why { kind = "button", label = "Save", label_hidden = true },
}
return ui.text { id = "said", table.concat(said, "|") }
"#;
    let refused = "needs a `kind`|\
        unknown kind `toggle`: one of switch, checkbox, radio, segmented, slider, stepper, button|\
        a switch needs a `value`|\
        unknown size `huge`: one of mini, small, regular, large|\
        a switch takes no `on_click`|\
        a switch takes no `ticks`|\
        a switch takes no `label_hidden`|\
        a segmented control needs `segments`|\
        `segments` is empty|\
        a segment needs a `label` or a `symbol`|\
        a segment with its label hidden needs a `symbol`|\
        a slider needs finite min < max|\
        a slider's `ticks` count its ends: two or more|\
        `snap` stops a slider at its `ticks`: give them|\
        a slider takes no `step`|\
        a stepper's step is positive|\
        a button takes no `value`|\
        unknown style `plain`: one of glass, prominent|\
        a button with its label hidden needs a `symbol`";
    // Whether or not anything hosts them: a mistake is one everywhere.
    assert_eq!(Harness::inline(APP).text("said"), refused);
    assert_eq!(hosting(APP).0.text("said"), refused);
}
