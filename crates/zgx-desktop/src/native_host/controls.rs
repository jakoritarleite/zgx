//! AppKit's controls for `zgx::native_control`: an `NSSwitch`, an `NSButton`
//! (a checkbox, a radio button, a glass button), an `NSSegmentedControl`, an
//! `NSSlider` or an `NSStepper`, each in a box the window's surfaces place as
//! they place any native view.
//!
//! The box is the node's: its frame the node's on screen and its bounds the
//! node's size in zgx's points, so a zoomed window or a scaled node shows
//! the control scaled, as it shows the rest.
//!
//! The control takes the pointer and nothing else. It refuses first
//! responder and is hidden from assistive technology: its node takes the
//! keys and speaks for it (accesskit answers for the window's view, so a
//! reader never reaches a subview of it).
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject, NSObjectProtocol},
    sel,
};
use objc2_app_kit::{
    NSAccessibility, NSBezelStyle, NSButton, NSButtonType, NSCellImagePosition, NSColor, NSControl,
    NSControlSize, NSControlStateValue, NSControlStateValueMixed, NSControlStateValueOff,
    NSControlStateValueOn, NSSegmentDistribution, NSSegmentSwitchTracking, NSSegmentedControl,
    NSSlider, NSStepper, NSSwitch, NSTintProminence, NSView,
};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString};
use std::rc::Rc;
use zgx::native_control::{
    ButtonStyle, CheckState, ControlEvent, ControlKind, ControlPane, ControlSize, NativeControl,
    WeakControlPane,
};

/// How far past its box a control's own paint may reach (a slider's knob,
/// a shadow) before the surfaces cut it, in points.
pub(crate) const BLEED: f32 = 8.;
/// An `NSSlider` has no width of its own: what `sizeToFit` gives one.
const TRACK: f64 = 100.;

/// A pane's view: the box the surfaces place, and the control in it.
struct Hosted {
    holder: Retained<NSView>,
    made: Made,
    /// Whether the control fills its box's width (a slider, a segmented
    /// control, a button) or keeps its own at the leading edge.
    stretches: bool,
    /// Hears the control's action: a control doesn't keep its target.
    _target: Retained<Target>,
}
enum Made {
    Switch(Retained<NSSwitch>),
    /// A checkbox, a radio button or a glass button.
    Button(Retained<NSButton>),
    Segmented(Retained<NSSegmentedControl>),
    Slider(Retained<NSSlider>),
    Stepper(Retained<NSStepper>),
}
impl Made {
    fn control(&self) -> &NSControl {
        match self {
            Self::Switch(view) => view,
            Self::Button(view) => view,
            Self::Segmented(view) => view,
            Self::Slider(view) => view,
            Self::Stepper(view) => view,
        }
    }
}

define_class!(
    // SAFETY: an NSObject subclass, main-thread only (a control sends its
    // action on the thread that tracks it), with nothing to clean up
    // beyond its ivar; `acted:` is an action's, taking its sender.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ZgxControlTarget"]
    #[ivars = WeakControlPane]
    struct Target;
    unsafe impl NSObjectProtocol for Target {}
    impl Target {
        #[unsafe(method(acted:))]
        fn acted(&self, _sender: &AnyObject) {
            if let Some(pane) = self.ivars().upgrade() {
                acted(&pane);
            }
        }
    }
);

/// Make `pane`'s view, showing what it says (`zgx::native_control::host`).
pub(crate) fn host(pane: &ControlPane) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let target = Target::alloc(mtm).set_ivars(pane.downgrade());
    // SAFETY: NSObject's `init`, on a fresh allocation with its ivar set.
    let target: Retained<Target> = unsafe { msg_send![super(target), init] };
    let control = pane.control();
    let made = make(&control, &target, mtm);
    let holder = NSView::new(mtm);
    holder.addSubview(made.control());
    // SAFETY: an empty array of children: nothing in the box is listed.
    unsafe { holder.setAccessibilityChildren(Some(&NSArray::new())) };
    let natural = show(&made, None, &control, mtm);
    let hosted = Rc::new(Hosted {
        holder,
        made,
        stretches: matches!(
            control.kind,
            ControlKind::Segmented { .. } | ControlKind::Slider { .. } | ControlKind::Button { .. }
        ),
        _target: target,
    });
    let shown = hosted.clone();
    pane.host(hosted, natural, move |was, wanted| {
        show(&shown.made, Some(was), wanted, mtm)
    });
}

/// The box holding `pane`'s control, for the surfaces to place.
pub(crate) fn view(pane: &ControlPane) -> Option<Retained<NSView>> {
    let held = pane.view()?;
    Some(held.downcast_ref::<Hosted>()?.holder.clone())
}

/// Lay `pane`'s control out in its box, now `size` (the node's, in zgx's
/// points) however large the box is placed: what stretches fills it, the
/// rest keep their own width at its leading edge. AppKit centres each in
/// the height it is given.
pub(crate) fn fit(pane: &ControlPane, size: (f64, f64)) {
    let Some(held) = pane.view() else {
        return;
    };
    let Some(hosted) = held.downcast_ref::<Hosted>() else {
        return;
    };
    let bounds = NSSize::new(size.0, size.1);
    if hosted.holder.bounds().size != bounds {
        hosted.holder.setBoundsSize(bounds);
    }
    let width = match hosted.stretches {
        true => size.0,
        false => size.0.min(f64::from(pane.natural().0)),
    };
    let frame = NSRect::new(NSPoint::new(0., 0.), NSSize::new(width, size.1));
    let control = hosted.made.control();
    if control.frame() != frame {
        control.setFrame(frame);
    }
}

fn make(control: &NativeControl, target: &Target, mtm: MainThreadMarker) -> Made {
    let made = match &control.kind {
        ControlKind::Switch { .. } => Made::Switch(NSSwitch::new(mtm)),
        ControlKind::Checkbox { .. } | ControlKind::Radio { .. } | ControlKind::Button { .. } => {
            let view = NSButton::new(mtm);
            match &control.kind {
                ControlKind::Checkbox { .. } => view.setButtonType(NSButtonType::Switch),
                ControlKind::Radio { .. } => view.setButtonType(NSButtonType::Radio),
                // Glass on macOS 26; before it, the system's push button.
                _ => view.setBezelStyle(match super::macos::glass_available() {
                    true => NSBezelStyle::Glass,
                    false => NSBezelStyle::Push,
                }),
            }
            Made::Button(view)
        }
        ControlKind::Segmented { .. } => {
            let view = NSSegmentedControl::new(mtm);
            view.setTrackingMode(NSSegmentSwitchTracking::SelectOne);
            // Equal widths: where its node's radios are laid out.
            view.setSegmentDistribution(NSSegmentDistribution::FillEqually);
            Made::Segmented(view)
        }
        ControlKind::Slider { .. } => {
            let view = NSSlider::new(mtm);
            view.setContinuous(true);
            Made::Slider(view)
        }
        ControlKind::Stepper { .. } => {
            let view = NSStepper::new(mtm);
            view.setValueWraps(false);
            Made::Stepper(view)
        }
    };
    let view = made.control();
    // SAFETY: a control doesn't retain its target, which `Hosted` keeps as
    // long as the control; `acted:` takes the control as its sender.
    unsafe {
        view.setTarget(Some(target));
        view.setAction(Some(sel!(acted:)));
    }
    view.setRefusesFirstResponder(true);
    view.setAccessibilityElement(false);
    made
}

/// Put `control` in `made`'s view, which shows `was` (none: just made),
/// and say the view's own size then, in points.
fn show(
    made: &Made,
    was: Option<&NativeControl>,
    control: &NativeControl,
    mtm: MainThreadMarker,
) -> (f32, f32) {
    let view = made.control();
    view.setEnabled(control.enabled);
    view.setControlSize(match control.size {
        ControlSize::Mini => NSControlSize::Mini,
        ControlSize::Small => NSControlSize::Small,
        ControlSize::Regular => NSControlSize::Regular,
        ControlSize::Large => NSControlSize::Large,
    });
    let tint = control.tint.map(|tint| {
        NSColor::colorWithSRGBRed_green_blue_alpha(
            f64::from(tint.0) / 255.,
            f64::from(tint.1) / 255.,
            f64::from(tint.2) / 255.,
            f64::from(tint.3) / 255.,
        )
    });
    let title = |view: &NSButton, label: &str| {
        if view.title().to_string() != label {
            view.setTitle(&NSString::from_str(label));
        }
    };
    match (made, &control.kind) {
        (Made::Switch(view), ControlKind::Switch { on }) => {
            let state = state_of(*on);
            if view.state() == state {
            } else if was.is_some() {
                // SAFETY: NSSwitch's animator proxy, which answers as the
                // switch does: through it the knob slides.
                let sliding: Retained<NSSwitch> = unsafe { msg_send![&**view, animator] };
                sliding.setState(state);
            } else {
                view.setState(state);
            }
        }
        (Made::Button(view), ControlKind::Checkbox { state, label }) => {
            view.setAllowsMixedState(*state == CheckState::Mixed);
            view.setState(match state {
                CheckState::Off => NSControlStateValueOff,
                CheckState::On => NSControlStateValueOn,
                CheckState::Mixed => NSControlStateValueMixed,
            });
            title(view, label);
        }
        (Made::Button(view), ControlKind::Radio { on, label }) => {
            view.setState(state_of(*on));
            title(view, label);
        }
        (
            Made::Button(view),
            ControlKind::Button {
                label,
                symbol,
                style,
            },
        ) => {
            title(view, label);
            let image = symbol.as_deref().and_then(crate::native_menu::symbol);
            view.setImagePosition(match (&image, label.is_empty()) {
                (None, _) => NSCellImagePosition::NoImage,
                (Some(_), true) => NSCellImagePosition::ImageOnly,
                (Some(_), false) => NSCellImagePosition::ImageLeading,
            });
            view.setImage(image.as_deref());
            let prominent = *style == ButtonStyle::ProminentGlass;
            // macOS 26's: the accent's glass. Before it, the accent's bezel.
            let prominence = view.respondsToSelector(sel!(setTintProminence:));
            if prominence {
                view.setTintProminence(match prominent {
                    true => NSTintProminence::Primary,
                    false => NSTintProminence::Automatic,
                });
            }
            let accent = (prominent && !prominence).then(NSColor::controlAccentColor);
            view.setBezelColor(tint.or(accent).as_deref());
        }
        (Made::Segmented(view), ControlKind::Segmented { segments, selected }) => {
            let same = was.is_some_and(|was| {
                matches!(&was.kind, ControlKind::Segmented { segments: old, .. } if old == segments)
            });
            if !same {
                view.setSegmentCount(segments.len() as isize);
                for (index, segment) in segments.iter().enumerate() {
                    let index = index as isize;
                    let label = match segment.label_hidden {
                        true => "",
                        false => segment.label.as_str(),
                    };
                    view.setLabel_forSegment(&NSString::from_str(label), index);
                    let image = segment
                        .symbol
                        .as_deref()
                        .and_then(crate::native_menu::symbol);
                    view.setImage_forSegment(image.as_deref(), index);
                }
            }
            let chosen = selected
                .filter(|index| *index < segments.len())
                .map_or(-1, |index| index as isize);
            if view.selectedSegment() != chosen {
                view.setSelectedSegment(chosen);
            }
            view.setSelectedSegmentBezelColor(tint.as_deref());
        }
        (
            Made::Slider(view),
            ControlKind::Slider {
                value,
                min,
                max,
                ticks,
                snap,
            },
        ) => {
            view.setMinValue(*min);
            view.setMaxValue(*max);
            view.setNumberOfTickMarks(ticks.map_or(0, |ticks| ticks as isize));
            view.setAllowsTickMarkValuesOnly(*snap);
            if view.doubleValue() != *value {
                view.setDoubleValue(*value);
            }
            view.setTrackFillColor(tint.as_deref());
            // macOS 26 leaves a slider with tick marks untinted unless told.
            if view.respondsToSelector(sel!(setTintProminence:)) {
                view.setTintProminence(match tint {
                    Some(_) => NSTintProminence::Primary,
                    None => NSTintProminence::Automatic,
                });
            }
        }
        (
            Made::Stepper(view),
            ControlKind::Stepper {
                value,
                min,
                max,
                step,
            },
        ) => {
            view.setMinValue(*min);
            view.setMaxValue(*max);
            view.setIncrement(*step);
            if view.doubleValue() != *value {
                view.setDoubleValue(*value);
            }
        }
        // Another kind of control than it was made as: which one a node
        // is, is read once (`zgx::native_control::native_control`).
        _ => {}
    }
    natural(made, control, mtm)
}

fn state_of(on: bool) -> NSControlStateValue {
    match on {
        true => NSControlStateValueOn,
        false => NSControlStateValueOff,
    }
}

/// `made`'s own size showing `control`, in points.
fn natural(made: &Made, control: &NativeControl, mtm: MainThreadMarker) -> (f32, f32) {
    let fitting = |view: &NSControl| {
        let size = view.fittingSize();
        (size.width.ceil(), size.height.ceil())
    };
    let (width, height) = match made {
        // Measured on macOS 26: an NSSwitch says 54 by 24 at every control
        // size, and draws these, centred in what it is given.
        Made::Switch(_) if super::macos::glass_available() => match control.size {
            ControlSize::Mini => (36., 17.),
            ControlSize::Small => (44., 20.),
            ControlSize::Regular => (54., 24.),
            ControlSize::Large => (64., 28.),
        },
        Made::Slider(view) => (TRACK, fitting(view).1),
        // A symbol alone is shorter than a title: as tall as a button of
        // its size with one, and no narrower than tall.
        Made::Button(view) if matches!(&control.kind, ControlKind::Button { label, .. } if label.is_empty()) =>
        {
            let titled = NSButton::new(mtm);
            titled.setBezelStyle(view.bezelStyle());
            titled.setControlSize(view.controlSize());
            titled.setTitle(&NSString::from_str("M"));
            let (width, height) = fitting(view);
            let height = height.max(fitting(&titled).1);
            (width.max(height), height)
        }
        made => fitting(made.control()),
    };
    (width as f32, height as f32)
}

/// The user changed `pane`'s view, which sent its action: tell the pane
/// what it shows now.
fn acted(pane: &ControlPane) {
    let Some(held) = pane.view() else {
        return;
    };
    let Some(hosted) = held.downcast_ref::<Hosted>() else {
        return;
    };
    let event = match (&hosted.made, &pane.shown().kind) {
        (Made::Switch(view), ControlKind::Switch { .. }) => {
            ControlEvent::Toggled(view.state() == NSControlStateValueOn)
        }
        (Made::Button(view), ControlKind::Checkbox { state, .. }) => {
            // A click checks a box that isn't checked. (AppKit's own next
            // state, where a mixed one is allowed, goes from clear to
            // mixed.)
            let on = *state != CheckState::On;
            view.setState(state_of(on));
            ControlEvent::Toggled(on)
        }
        // (AppKit leaves a radio button that is on, on.)
        (Made::Button(_), ControlKind::Radio { .. }) => ControlEvent::Toggled(true),
        (Made::Button(_), ControlKind::Button { .. }) => ControlEvent::Pressed,
        (Made::Segmented(view), ControlKind::Segmented { .. }) => {
            match usize::try_from(view.selectedSegment()) {
                Ok(index) => ControlEvent::Selected(index),
                Err(_) => return,
            }
        }
        (Made::Slider(view), ControlKind::Slider { .. }) => ControlEvent::Moved(view.doubleValue()),
        (Made::Stepper(view), ControlKind::Stepper { .. }) => {
            ControlEvent::Moved(view.doubleValue())
        }
        _ => return,
    };
    pane.acted(event);
}
