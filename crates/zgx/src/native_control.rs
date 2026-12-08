//! Native controls: the system's own switch, checkbox, radio button,
//! segmented control, slider, stepper and glass button.
//!
//! Where a window's host shows them (macOS: AppKit's, Liquid Glass on macOS
//! 26), a [`native_control`] is a native view ([`crate::native_view`]) the
//! system draws and tracks, and one node to zgx: its role, name and value to
//! assistive technology, a Tab stop, and the keys that move it. The pointer
//! goes to the system's view, and what the user does there comes back as a
//! [`ControlEvent`].
//!
//! It shows what the app says, as a controlled input does: a change the app
//! doesn't take up is undone, and one it does take up isn't pushed back at
//! the view that made it.
//!
//! Where nothing hosts them (other platforms, a renderer with no native
//! views) it is an empty box: ask [`hosted`] and draw the control where it
//! says no. A popup window (a popover's, a menu's) shows no native views:
//! a control in one keeps its node and draws nothing, so draw it there too.
use crate::compose::prelude::*;
use crate::native_view::{NativeContent, NativeViews};
use crate::reactive::{Runtime, Signal};
use crate::scene::Color;
use crate::semantics::Role;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// A control of the system's, as it should show.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeControl {
    /// Which control, and its value.
    pub kind: ControlKind,
    /// Whether the user may change it.
    pub enabled: bool,
    /// Which of the system's sizes.
    pub size: ControlSize,
    /// A colour over the system's accent, where the control takes one: a
    /// slider's filled track, a segmented control's chosen segment, a
    /// button's glass. A switch, checkbox, radio button and stepper have
    /// none: they follow the system's accent.
    pub tint: Option<Color>,
}

/// The system's control sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlSize {
    /// The smallest.
    Mini,
    /// Between mini and regular.
    Small,
    /// The system's default.
    #[default]
    Regular,
    /// The largest.
    Large,
}

/// Which control, and what it holds.
#[derive(Clone, Debug, PartialEq)]
pub enum ControlKind {
    /// On or off, sliding.
    Switch {
        /// Whether it is on.
        on: bool,
    },
    /// A box checked, clear, or neither, with its title beside it.
    Checkbox {
        /// What its box shows.
        state: CheckState,
        /// Its title; empty for the box alone.
        label: String,
    },
    /// One choice of several, with its title beside it.
    Radio {
        /// Whether it is the chosen one.
        on: bool,
        /// Its title; empty for the button alone.
        label: String,
    },
    /// Segments side by side, one chosen.
    Segmented {
        /// Its segments, in order.
        segments: Vec<Segment>,
        /// The chosen segment's index, if any is.
        selected: Option<usize>,
    },
    /// A knob on a track.
    Slider {
        /// Where its knob is.
        value: f64,
        /// Its track's start.
        min: f64,
        /// Its track's end.
        max: f64,
        /// How many tick marks its track shows, its ends included.
        ticks: Option<u32>,
        /// Whether its knob stops only at tick marks.
        snap: bool,
    },
    /// Two arrows stepping a number up and down.
    Stepper {
        /// The number.
        value: f64,
        /// The least it steps to.
        min: f64,
        /// The most it steps to.
        max: f64,
        /// How far an arrow steps it.
        step: f64,
    },
    /// A button of glass.
    Button {
        /// Its title; empty for its symbol alone.
        label: String,
        /// A system symbol's name (SF Symbols) beside its title.
        symbol: Option<String>,
        /// Which glass.
        style: ButtonStyle,
    },
}

/// What a checkbox's box shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckState {
    /// Clear.
    #[default]
    Off,
    /// Checked.
    On,
    /// Neither: some of what it stands for is on.
    Mixed,
}

/// One segment of a segmented control.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Segment {
    /// Its title, which names it; empty for its symbol alone.
    pub label: String,
    /// A system symbol's name (SF Symbols).
    pub symbol: Option<String>,
    /// Whether its label names it and isn't drawn: its symbol alone.
    pub label_hidden: bool,
}

/// Which glass a button is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonStyle {
    /// Clear glass.
    #[default]
    Glass,
    /// Glass in the accent colour (or its tint): the one to press.
    ProminentGlass,
}

/// What the user did to a control.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ControlEvent {
    /// A switch, checkbox or radio button turned on or off.
    Toggled(bool),
    /// A segment chosen, by its index.
    Selected(usize),
    /// A slider or stepper moved to a value.
    Moved(f64),
    /// A button pressed.
    Pressed,
}

impl NativeControl {
    /// This control once the user did `event` to it.
    fn after(&self, event: ControlEvent) -> Self {
        let mut next = self.clone();
        match (&mut next.kind, event) {
            (
                ControlKind::Switch { on } | ControlKind::Radio { on, .. },
                ControlEvent::Toggled(to),
            ) => *on = to,
            (ControlKind::Checkbox { state, .. }, ControlEvent::Toggled(to)) => {
                *state = if to { CheckState::On } else { CheckState::Off };
            }
            (ControlKind::Segmented { selected, .. }, ControlEvent::Selected(index)) => {
                *selected = Some(index);
            }
            (
                ControlKind::Slider { value, .. } | ControlKind::Stepper { value, .. },
                ControlEvent::Moved(to),
            ) => *value = to,
            _ => {}
        }
        next
    }
    /// Whether a switch, checkbox or radio button is on.
    fn on(&self) -> bool {
        match &self.kind {
            ControlKind::Switch { on } | ControlKind::Radio { on, .. } => *on,
            ControlKind::Checkbox { state, .. } => *state == CheckState::On,
            _ => false,
        }
    }
    /// A slider's or stepper's number.
    fn number(&self) -> f64 {
        match &self.kind {
            ControlKind::Slider { value, .. } | ControlKind::Stepper { value, .. } => *value,
            _ => 0.,
        }
    }
    /// The title the control draws, which names it.
    fn title(&self) -> &str {
        match &self.kind {
            ControlKind::Checkbox { label, .. }
            | ControlKind::Radio { label, .. }
            | ControlKind::Button { label, .. } => label,
            _ => "",
        }
    }
}

/// What hosts a runtime's native controls: given a pane, it makes its view
/// ([`ControlPane::host`]).
type Host = Rc<dyn Fn(&ControlPane)>;
#[derive(Default)]
struct Hosts(RefCell<Option<Host>>);
fn hosts(runtime: &Runtime) -> Rc<Hosts> {
    runtime.extension(|_| Hosts::default())
}
/// Show `runtime`'s native controls with `make`: it is given each control's
/// pane as its node is built, and makes the platform's view for it
/// ([`ControlPane::host`]). A desktop host that has the controls calls it
/// (`zgx-desktop`, on macOS).
pub fn host(runtime: &Runtime, make: impl Fn(&ControlPane) + 'static) {
    *hosts(runtime).0.borrow_mut() = Some(Rc::new(make));
}
/// Whether something shows `runtime`'s native controls ([`host`]). Without
/// it a [`native_control`] is an empty box: draw the control instead.
pub fn hosted(runtime: &Runtime) -> bool {
    hosts(runtime).0.borrow().is_some()
}

/// A native control for its host to show.
#[derive(Clone)]
pub struct ControlPane(Rc<Pane>);
/// A [`ControlPane`] that doesn't keep it: what its view's actions hold.
#[derive(Clone)]
pub struct WeakControlPane(Weak<Pane>);
struct Pane {
    /// What the app says it shows.
    wanted: Signal<NativeControl>,
    /// What its view shows: what was last put there, and what the user did
    /// since.
    shown: RefCell<NativeControl>,
    /// The user's changes the app hasn't heard yet: `wanted` is stale
    /// until it has.
    untold: Cell<u32>,
    /// Its view's own size in points.
    natural: Signal<(f32, f32)>,
    listener: RefCell<Box<dyn FnMut(ControlEvent)>>,
    hosting: RefCell<Option<Hosting>>,
}
struct Hosting {
    view: Rc<dyn Any>,
    update: Box<Update>,
}
type Update = dyn Fn(&NativeControl, &NativeControl) -> (f32, f32);
impl ControlPane {
    fn new(
        runtime: &Runtime,
        control: NativeControl,
        listener: impl FnMut(ControlEvent) + 'static,
    ) -> Self {
        Self(Rc::new(Pane {
            wanted: runtime.signal(control.clone()),
            shown: RefCell::new(control),
            untold: Cell::new(0),
            natural: runtime.signal((0., 0.)),
            listener: RefCell::new(Box::new(listener)),
            hosting: RefCell::new(None),
        }))
    }
    /// What it should show.
    pub fn control(&self) -> NativeControl {
        self.0.wanted.with_untracked(Clone::clone)
    }
    /// What its view shows: what `update` last put there ([`Self::host`]),
    /// and what the user did since ([`Self::acted`]).
    pub fn shown(&self) -> NativeControl {
        self.0.shown.borrow().clone()
    }
    /// Its view's own size in points, showing what it shows now.
    pub fn natural(&self) -> (f32, f32) {
        self.0.natural.with_untracked(|natural| *natural)
    }
    /// The platform's view its host made for it.
    pub fn view(&self) -> Option<Rc<dyn Any>> {
        self.0
            .hosting
            .borrow()
            .as_ref()
            .map(|hosting| hosting.view.clone())
    }
    /// Keep the view its host made, showing [`Self::control`] at its own
    /// size `natural` (points). `update(shown, wanted)` changes the view
    /// from what it shows to what it should and returns its size then.
    pub fn host(
        &self,
        view: Rc<dyn Any>,
        natural: (f32, f32),
        update: impl Fn(&NativeControl, &NativeControl) -> (f32, f32) + 'static,
    ) {
        *self.0.hosting.borrow_mut() = Some(Hosting {
            view,
            update: Box::new(update),
        });
        self.0.natural.set(natural);
    }
    /// The user did `event` to the view, which shows it already. The app
    /// hears it at the event loop's next safe point
    /// ([`crate::native_view::post`]): a view's action arrives inside the
    /// platform's own dispatch.
    pub fn acted(&self, event: ControlEvent) {
        let shown = self.0.shown.borrow().after(event);
        *self.0.shown.borrow_mut() = shown;
        self.0.untold.set(self.0.untold.get() + 1);
        let pane = self.clone();
        crate::native_view::post(move || {
            pane.emit(event);
            pane.0.untold.set(pane.0.untold.get() - 1);
            pane.sync();
        });
    }
    /// A handle that doesn't keep the pane.
    pub fn downgrade(&self) -> WeakControlPane {
        WeakControlPane(Rc::downgrade(&self.0))
    }
    /// Whether `other` is this same pane, not one that shows as much.
    pub(crate) fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
    fn emit(&self, event: ControlEvent) {
        // (Not while it is already hearing one: a listener that turns the
        // control it hears.)
        if let Ok(mut listener) = self.0.listener.try_borrow_mut() {
            listener(event);
        }
    }
    fn want(&self, control: NativeControl) {
        if self.0.wanted.set(control) {
            self.sync();
        }
    }
    /// Put what the app wants in the view, unless the user changed the
    /// view and the app hasn't heard: what it wants then is from before.
    fn sync(&self) {
        if self.0.untold.get() > 0 {
            return;
        }
        let wanted = self.control();
        if *self.0.shown.borrow() == wanted {
            return;
        }
        let shown = self.0.shown.replace(wanted.clone());
        let natural = self
            .0
            .hosting
            .borrow()
            .as_ref()
            .map(|hosting| (hosting.update)(&shown, &wanted));
        if let Some(natural) = natural {
            self.0.natural.set(natural);
        }
    }
}
impl WeakControlPane {
    /// The pane, while its node is mounted.
    pub fn upgrade(&self) -> Option<ControlPane> {
        self.0.upgrade().map(ControlPane)
    }
}

/// The system's control `control` describes, which runs again when state it
/// reads changes; `on_event` hears what the user does to it, by pointer,
/// key or assistive technology. It shows what `control` says: a change is
/// kept by `on_event` changing that state.
///
/// Laid out like any box, at the control's own size unless given another.
/// Which control it is (its [`ControlKind`]'s variant) is read once. A
/// checkbox, radio button or button is named by its title; name the others,
/// and one with no title (a button's symbol alone), with `accessible_label`.
///
/// Where the window hosts none ([`hosted`], and its native views) it is an
/// empty box.
pub fn native_control(
    mut control: impl FnMut() -> NativeControl + 'static,
    on_event: impl FnMut(ControlEvent) + 'static,
) -> View {
    component(move |cx| {
        let runtime = cx.runtime();
        let natives = cx
            .try_service::<NativeViews>()
            .filter(|natives| natives.supported());
        let make = hosts(&runtime).0.borrow().clone();
        let (Some(natives), Some(make)) = (natives, make) else {
            return div();
        };
        let first = control();
        let pane = ControlPane::new(&runtime, first.clone(), on_event);
        make(&pane);
        let wanting = pane.clone();
        cx.retain(runtime.effect(move || wanting.want(control())));
        let natural = pane.0.natural.clone();
        // Its size is its content's, so a box given a size, or stretched,
        // keeps it.
        let sizer = div().pointer_events(false).reactive_style(move || {
            let (width, height) = natural.get();
            Styles::new().w(width).h(height)
        });
        let registered = pane.clone();
        let root = spoken(div().relative().child(sizer), &first, &pane, &runtime)
            .focus(|ring| {
                ring.outline_width(2.)
                    .outline_color(tok::FOCUS_RING)
                    .outline_offset(1.)
            })
            .disabled_when({
                let wanted = pane.0.wanted.clone();
                move || !wanted.with(|control| control.enabled)
            });
        root.on_mount(move |handle| {
            if let Some(scene) = handle.scene()
                && let Ok(mut scene) = scene.try_borrow_mut()
            {
                scene.set_platform_painted(handle.node(), true);
            }
            handle.retain(natives.register(handle.node(), NativeContent::Control(registered)));
        })
    })
}

/// `root` as assistive technology and the keyboard take the control: the
/// system's view is hidden from both, so its node speaks and listens.
fn spoken(root: View, first: &NativeControl, pane: &ControlPane, runtime: &Runtime) -> View {
    let wanted = pane.0.wanted.clone();
    let named = {
        let wanted = wanted.clone();
        move |root: View| root.accessible_label_when(move || wanted.with(|c| c.title().to_owned()))
    };
    let toggled = |root: View, role: Role, turns_off: bool| {
        let (checked, pane) = (wanted.clone(), pane.clone());
        root.role(role)
            .checked_when(move || checked.with(NativeControl::on))
            .on_click(move || {
                let on = pane.0.wanted.with_untracked(NativeControl::on);
                pane.emit(ControlEvent::Toggled(!(turns_off && on)));
            })
    };
    let moved = |root: View, role: Role, (min, max): (f64, f64), step: f64| {
        let (value, pane) = (wanted.clone(), pane.clone());
        let root = root
            .role(role)
            .numeric_when(min, max, move || value.with(NativeControl::number));
        // (A range or step that is none moves nowhere.)
        if !(min < max && step.is_finite() && step > 0.) {
            return root;
        }
        root.adjustable(step, move |value| pane.emit(ControlEvent::Moved(value)))
            .adjustable_keys()
    };
    match &first.kind {
        ControlKind::Switch { .. } => toggled(root, Role::Switch, true),
        ControlKind::Checkbox { .. } => {
            let (mixed, runtime) = (wanted.clone(), runtime.clone());
            named(toggled(root, Role::CheckBox, true)).on_mount(move |handle| {
                let node = handle.clone();
                handle.retain(runtime.effect(move || {
                    let mixed = mixed.with(|control| {
                        matches!(
                            control.kind,
                            ControlKind::Checkbox {
                                state: CheckState::Mixed,
                                ..
                            }
                        )
                    });
                    node.update_semantics(|node| node.mixed = mixed);
                }));
            })
        }
        ControlKind::Radio { .. } => named(toggled(root, Role::RadioButton, false)),
        ControlKind::Button { .. } => {
            let pane = pane.clone();
            named(root.role(Role::Button)).on_click(move || pane.emit(ControlEvent::Pressed))
        }
        ControlKind::Slider {
            min, max, ticks, ..
        } => {
            // A step: from a tick mark to the next, or a hundredth of its
            // track, as a drawn slider's.
            let steps = match ticks {
                Some(ticks) if *ticks > 1 => f64::from(*ticks - 1),
                _ => 100.,
            };
            moved(root, Role::Slider, (*min, *max), (max - min) / steps)
        }
        ControlKind::Stepper { min, max, step, .. } => {
            moved(root, Role::SpinButton, (*min, *max), *step)
        }
        ControlKind::Segmented { segments, .. } => {
            // A radio for each segment, over where the system lays them
            // out (equal widths): what a reader moves among.
            let mut radios = row()
                .absolute()
                .left(0.)
                .top(0.)
                .w_full()
                .h_full()
                .pointer_events(false);
            for (index, segment) in segments.iter().enumerate() {
                let (chosen, pane) = (wanted.clone(), pane.clone());
                let name = match segment.label.is_empty() {
                    true => segment.symbol.clone().unwrap_or_default(),
                    false => segment.label.clone(),
                };
                radios = radios.child(
                    div()
                        .flex_grow(1.)
                        .flex_basis(0.)
                        .h_full()
                        .pointer_events(false)
                        .role(Role::RadioButton)
                        .accessible_label(name)
                        .checked_when(move || {
                            chosen.with(|control| {
                                matches!(
                                    control.kind,
                                    ControlKind::Segmented { selected, .. }
                                        if selected == Some(index)
                                )
                            })
                        })
                        .on_click(move || pane.emit(ControlEvent::Selected(index))),
                );
            }
            root.role(Role::RadioGroup).child(radios)
        }
    }
}
