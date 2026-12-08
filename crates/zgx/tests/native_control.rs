//! A native control: a native view where something hosts it, showing what
//! the app says and telling it what the user does, and one node that speaks
//! and takes the keys for it.
use std::{cell::RefCell, rc::Rc};
use zgx::{
    compose::prelude::*,
    input::{InputEvent, Key, Modifiers},
    native_control::{
        ButtonStyle, CheckState, ControlEvent, ControlKind, ControlPane, ControlSize,
        NativeControl, Segment, host, hosted, native_control,
    },
    native_view::{NativeContent, NativeViews, PlaneSplit, PointerRoute, deliver_posted},
    scene::NodeId,
    semantics::Role,
    widgets::Ui,
};

fn control(kind: ControlKind) -> NativeControl {
    NativeControl {
        kind,
        enabled: true,
        size: ControlSize::Regular,
        tint: None,
    }
}
/// What a host's view was changed from and to, each time it was.
type Updates = Rc<RefCell<Vec<(NativeControl, NativeControl)>>>;
/// A window that hosts native controls, as a desktop's does: each pane's
/// view is `natural` large, and its changes are kept in `updates`.
struct Hosted {
    ui: Ui,
    natives: NativeViews,
    panes: Rc<RefCell<Vec<ControlPane>>>,
    updates: Updates,
}
fn hosting(natural: (f32, f32)) -> Hosted {
    let natives = NativeViews::new();
    natives.set_supported(true);
    let ui = Ui::new(400., 300.);
    let (panes, updates) = (Rc::new(RefCell::new(Vec::new())), Updates::default());
    let (made, changed) = (panes.clone(), updates.clone());
    host(&ui.runtime, move |pane| {
        let changed = changed.clone();
        pane.host(Rc::new(()), natural, move |shown, wanted| {
            changed.borrow_mut().push((shown.clone(), wanted.clone()));
            natural
        });
        made.borrow_mut().push(pane.clone());
    });
    Hosted {
        ui,
        natives,
        panes,
        updates,
    }
}
impl Hosted {
    /// Mounts `view`, a control or what holds one, and finds the control.
    fn mount(&mut self, view: View) -> NodeId {
        let mounted = self.ui.mount(provide(self.natives.clone(), view));
        self.ui.prepare_frame();
        mounted.find("control").expect("the control's node")
    }
    fn pane(&self) -> ControlPane {
        self.panes.borrow().last().expect("a hosted pane").clone()
    }
    fn press(&mut self, key: Key) {
        self.ui.dispatch(InputEvent::KeyDown {
            key: key.clone(),
            modifiers: Modifiers::default(),
            repeat: false,
        });
        self.ui.dispatch(InputEvent::KeyUp {
            key,
            modifiers: Modifiers::default(),
        });
    }
}
/// A switch that is on as `on` says, and a listener that keeps what the
/// user does in it (`takes`) or leaves it.
fn switch(on: &zgx::reactive::Signal<bool>, takes: bool) -> View {
    let (read, write) = (on.clone(), on.clone());
    native_control(
        move || control(ControlKind::Switch { on: read.get() }),
        move |event| {
            if let (ControlEvent::Toggled(to), true) = (event, takes) {
                write.set(to);
            }
        },
    )
    .id("control")
}

#[test]
fn where_nothing_hosts_it_it_is_an_empty_box() {
    let natives = NativeViews::new();
    natives.set_supported(true);
    let mut ui = Ui::new(400., 300.);
    assert!(!hosted(&ui.runtime));
    let on = ui.signal(false);
    ui.mount(provide(natives.clone(), switch(&on, true)));
    ui.prepare_frame();
    assert!(natives.is_empty());
}

#[test]
fn a_window_without_native_views_shows_none_though_the_runtime_hosts_them() {
    let mut h = hosting((54., 24.));
    // A software renderer's window, a headless one: `supported` is unset.
    h.natives = NativeViews::new();
    let on = h.ui.signal(false);
    h.mount(switch(&on, true));
    assert!(hosted(&h.ui.runtime));
    assert!(h.natives.is_empty() && h.panes.borrow().is_empty());
}

#[test]
fn it_is_a_native_view_as_large_as_its_hosts_view_unless_given_a_size() {
    let mut h = hosting((54., 24.));
    let on = h.ui.signal(false);
    let node = h.mount(row().child(switch(&on, true)));
    let [(native, NativeContent::Control(_))] = &h.natives.views()[..] else {
        panic!("one native control")
    };
    assert_eq!(*native, node);
    assert!(h.ui.scene.borrow().is_platform_painted(node));
    let bounds = h.ui.scene.borrow().bounds(node);
    assert_eq!((bounds.width, bounds.height), (54., 24.));

    let mut h = hosting((54., 24.));
    let on = h.ui.signal(false);
    let node = h.mount(row().child(switch(&on, true).w(120.)));
    let bounds = h.ui.scene.borrow().bounds(node);
    assert_eq!((bounds.width, bounds.height), (120., 24.));
}

#[test]
fn its_box_follows_its_views_size_as_its_title_changes() {
    let natives = NativeViews::new();
    natives.set_supported(true);
    let mut ui = Ui::new(400., 300.);
    // A view as wide as its title is long.
    let wide = |control: &NativeControl| match &control.kind {
        ControlKind::Button { label, .. } => (10. * label.len() as f32, 24.),
        _ => (0., 0.),
    };
    host(&ui.runtime, move |pane| {
        pane.host(Rc::new(()), wide(&pane.control()), move |_, wanted| {
            wide(wanted)
        });
    });
    let title = ui.signal("Save".to_owned());
    let read = title.clone();
    let mounted = ui.mount(provide(
        natives,
        row().child(
            native_control(
                move || {
                    control(ControlKind::Button {
                        label: read.get(),
                        symbol: None,
                        style: ButtonStyle::Glass,
                    })
                },
                |_| {},
            )
            .id("control"),
        ),
    ));
    ui.prepare_frame();
    let node = mounted.find("control").unwrap();
    assert_eq!(ui.scene.borrow().bounds(node).width, 40.);
    title.set("Save all".to_owned());
    ui.prepare_frame();
    assert_eq!(ui.scene.borrow().bounds(node).width, 80.);
    assert_eq!(ui.semantics.borrow().get(node).unwrap().label, "Save all");
}

#[test]
fn what_the_app_says_is_put_in_the_view() {
    let mut h = hosting((54., 24.));
    let on = h.ui.signal(false);
    h.mount(switch(&on, true));
    assert!(h.updates.borrow().is_empty(), "made showing what it says");
    on.set(true);
    assert_eq!(
        *h.updates.borrow(),
        [(
            control(ControlKind::Switch { on: false }),
            control(ControlKind::Switch { on: true })
        )]
    );
    assert_eq!(h.pane().shown(), control(ControlKind::Switch { on: true }));
}

#[test]
fn what_the_user_does_reaches_the_app_and_is_not_put_back_in_the_view() {
    let mut h = hosting((54., 24.));
    let on = h.ui.signal(false);
    h.mount(switch(&on, true));
    // The view's action: it shows the change already.
    h.pane().acted(ControlEvent::Toggled(true));
    assert!(!on.get(), "heard at the loop's next safe point, not inside");
    assert!(deliver_posted());
    assert!(on.get());
    assert_eq!(h.pane().shown(), control(ControlKind::Switch { on: true }));
    assert!(h.updates.borrow().is_empty(), "the view made the change");
}

#[test]
fn a_change_the_app_does_not_take_up_is_undone_in_the_view() {
    let mut h = hosting((54., 24.));
    let on = h.ui.signal(false);
    h.mount(switch(&on, false));
    h.pane().acted(ControlEvent::Toggled(true));
    deliver_posted();
    assert_eq!(
        *h.updates.borrow(),
        [(
            control(ControlKind::Switch { on: true }),
            control(ControlKind::Switch { on: false })
        )]
    );
}

#[test]
fn a_drag_is_not_fought_by_what_the_app_said_before_it_heard_of_it() {
    let mut h = hosting((100., 16.));
    let value = h.ui.signal(0.);
    let (read, write) = (value.clone(), value.clone());
    let slider = move |value: f64| {
        control(ControlKind::Slider {
            value,
            min: 0.,
            max: 1.,
            ticks: None,
            snap: false,
        })
    };
    h.mount(
        native_control(
            move || slider(read.get()),
            // The app keeps tenths.
            move |event| {
                if let ControlEvent::Moved(to) = event {
                    write.set((to * 10.).round() / 10.);
                }
            },
        )
        .id("control"),
    );
    // Three of a drag's moves before the loop turns.
    for to in [0.2, 0.31, 0.44] {
        h.pane().acted(ControlEvent::Moved(to));
    }
    deliver_posted();
    assert_eq!(value.get(), 0.4);
    // Only where the app ended, once it had heard every move: no knob
    // pulled back to 0.2 or 0.3 on the way.
    assert_eq!(*h.updates.borrow(), [(slider(0.44), slider(0.4))]);
}

#[test]
fn a_switch_speaks_and_takes_space_as_its_node() {
    let mut h = hosting((54., 24.));
    let on = h.ui.signal(false);
    let node = h.mount(switch(&on, true).accessible_label("Wi-Fi"));
    {
        let semantics = h.ui.semantics.borrow();
        let spoken = semantics.get(node).unwrap();
        assert_eq!(
            (spoken.role, spoken.label.as_str(), spoken.checked),
            (Role::Switch, "Wi-Fi", Some(false))
        );
    }
    // Tab reaches it; Space turns it, and the view is told.
    h.press(Key::Tab);
    assert_eq!(h.ui.input.focused(), Some(node));
    h.press(Key::Space);
    assert!(on.get());
    assert_eq!(
        h.ui.semantics.borrow().get(node).unwrap().checked,
        Some(true)
    );
    assert_eq!(h.updates.borrow().len(), 1);
    // Assistive technology's press.
    h.ui.input
        .dispatch_to(&h.ui.scene, node, InputEvent::Activate);
    assert!(!on.get());
}

#[test]
fn a_disabled_control_takes_no_keys_and_says_so() {
    let mut h = hosting((54., 24.));
    let (enabled, heard) = (h.ui.signal(true), Rc::new(RefCell::new(Vec::new())));
    let (read, hears) = (enabled.clone(), heard.clone());
    let node = h.mount(
        native_control(
            move || NativeControl {
                enabled: read.get(),
                ..control(ControlKind::Switch { on: false })
            },
            move |event| hears.borrow_mut().push(event),
        )
        .id("control"),
    );
    enabled.set(false);
    assert!(h.ui.semantics.borrow().get(node).unwrap().disabled);
    h.ui.input
        .dispatch_to(&h.ui.scene, node, InputEvent::Activate);
    assert!(heard.borrow().is_empty());
    enabled.set(true);
    h.ui.input
        .dispatch_to(&h.ui.scene, node, InputEvent::Activate);
    assert_eq!(*heard.borrow(), [ControlEvent::Toggled(true)]);
}

#[test]
fn a_mixed_checkbox_says_so_and_a_press_checks_it() {
    let mut h = hosting((55., 16.));
    let state = h.ui.signal(CheckState::Mixed);
    let (read, write) = (state.clone(), state.clone());
    let node = h.mount(
        native_control(
            move || {
                control(ControlKind::Checkbox {
                    state: read.get(),
                    label: "All".into(),
                })
            },
            move |event| {
                if let ControlEvent::Toggled(on) = event {
                    write.set(if on { CheckState::On } else { CheckState::Off });
                }
            },
        )
        .id("control"),
    );
    {
        let semantics = h.ui.semantics.borrow();
        let spoken = semantics.get(node).unwrap();
        assert_eq!(
            (spoken.role, spoken.label.as_str(), spoken.mixed),
            (Role::CheckBox, "All", true)
        );
    }
    h.ui.input
        .dispatch_to(&h.ui.scene, node, InputEvent::Activate);
    assert_eq!(state.get(), CheckState::On);
    let semantics = h.ui.semantics.borrow();
    let spoken = semantics.get(node).unwrap();
    assert_eq!((spoken.checked, spoken.mixed), (Some(true), false));
}

#[test]
fn a_radio_button_stays_on_when_pressed_again() {
    let mut h = hosting((55., 16.));
    let heard = Rc::new(RefCell::new(Vec::new()));
    let hears = heard.clone();
    let node = h.mount(
        native_control(
            || {
                control(ControlKind::Radio {
                    on: true,
                    label: "Dark".into(),
                })
            },
            move |event| hears.borrow_mut().push(event),
        )
        .id("control"),
    );
    assert_eq!(
        h.ui.semantics.borrow().get(node).unwrap().role,
        Role::RadioButton
    );
    h.ui.input
        .dispatch_to(&h.ui.scene, node, InputEvent::Activate);
    assert_eq!(*heard.borrow(), [ControlEvent::Toggled(true)]);
}

#[test]
fn a_slider_and_a_stepper_take_the_arrows_and_assistive_technologys_values() {
    let mut h = hosting((100., 16.));
    let value = h.ui.signal(2.);
    let (read, write) = (value.clone(), value.clone());
    let node = h.mount(
        native_control(
            move || {
                control(ControlKind::Slider {
                    value: read.get(),
                    min: 0.,
                    max: 4.,
                    ticks: Some(5),
                    snap: true,
                })
            },
            move |event| {
                if let ControlEvent::Moved(to) = event {
                    write.set(to);
                }
            },
        )
        .id("control"),
    );
    {
        let semantics = h.ui.semantics.borrow();
        let spoken = semantics.get(node).unwrap();
        assert_eq!(
            (spoken.role, spoken.min, spoken.max, spoken.numeric_value),
            (Role::Slider, Some(0.), Some(4.), Some(2.))
        );
    }
    // A step is from one tick mark to the next.
    h.press(Key::Tab);
    h.press(Key::ArrowRight);
    assert_eq!(value.get(), 3.);
    h.ui.input
        .dispatch_to(&h.ui.scene, node, InputEvent::Decrement);
    assert_eq!(value.get(), 2.);
    assert!(h.ui.set_accessible_numeric_value(node, 9.));
    assert_eq!(value.get(), 4.);

    let mut h = hosting((20., 24.));
    let count = h.ui.signal(5.);
    let (read, write) = (count.clone(), count.clone());
    let node = h.mount(
        native_control(
            move || {
                control(ControlKind::Stepper {
                    value: read.get(),
                    min: 0.,
                    max: 10.,
                    step: 5.,
                })
            },
            move |event| {
                if let ControlEvent::Moved(to) = event {
                    write.set(to);
                }
            },
        )
        .id("control"),
    );
    assert_eq!(
        h.ui.semantics.borrow().get(node).unwrap().role,
        Role::SpinButton
    );
    h.ui.input
        .dispatch_to(&h.ui.scene, node, InputEvent::Increment);
    assert_eq!(count.get(), 10.);
}

#[test]
fn a_segmented_control_is_a_radio_group_of_its_segments() {
    let mut h = hosting((180., 24.));
    let selected = h.ui.signal(Some(0));
    let (read, write) = (selected.clone(), selected.clone());
    let node = h.mount(
        native_control(
            move || {
                control(ControlKind::Segmented {
                    segments: vec![
                        Segment {
                            label: "List".into(),
                            symbol: Some("list.bullet".into()),
                            label_hidden: true,
                        },
                        Segment {
                            symbol: Some("square.grid.2x2".into()),
                            ..Segment::default()
                        },
                    ],
                    selected: read.get(),
                })
            },
            move |event| {
                if let ControlEvent::Selected(index) = event {
                    write.set(Some(index));
                }
            },
        )
        .id("control")
        .accessible_label("View"),
    );
    let radios: Vec<NodeId> = {
        let (scene, semantics) = (h.ui.scene.borrow(), h.ui.semantics.borrow());
        let group = semantics.get(node).unwrap();
        assert_eq!(
            (group.role, group.label.as_str()),
            (Role::RadioGroup, "View")
        );
        let mut found = Vec::new();
        let mut pending = scene.children(node).to_vec();
        while let Some(id) = pending.pop() {
            pending.extend(scene.children(id).iter().rev().copied());
            if semantics
                .get(id)
                .is_some_and(|n| n.role == Role::RadioButton)
            {
                found.push(id);
            }
        }
        found.sort_by(|a, b| scene.bounds(*a).x.total_cmp(&scene.bounds(*b).x));
        found
    };
    let said = |h: &Hosted, id: NodeId| {
        let semantics = h.ui.semantics.borrow();
        let radio = semantics.get(id).unwrap();
        (radio.label.clone(), radio.checked)
    };
    // Named by its label, drawn or not, or its symbol where it has none.
    assert_eq!(said(&h, radios[0]), ("List".to_owned(), Some(true)));
    assert_eq!(
        said(&h, radios[1]),
        ("square.grid.2x2".to_owned(), Some(false))
    );
    // Each over its half of the control.
    let (first, second) = {
        let scene = h.ui.scene.borrow();
        (scene.bounds(radios[0]), scene.bounds(radios[1]))
    };
    assert_eq!((first.width, second.x - first.x), (90., 90.));
    h.ui.input
        .dispatch_to(&h.ui.scene, radios[1], InputEvent::Activate);
    assert_eq!(selected.get(), Some(1));
    assert_eq!(said(&h, radios[1]).1, Some(true));
    // One Tab stop: the arrows move the choice, as a radio group's.
    h.ui.input.focus(&h.ui.scene, Some(radios[1]));
    h.press(Key::ArrowLeft);
    assert_eq!(selected.get(), Some(0));
}

#[test]
fn the_pointer_over_it_goes_to_the_systems_view() {
    let mut h = hosting((180., 24.));
    let node = h.mount(
        div().w(400.).h(300.).child(
            native_control(
                || {
                    control(ControlKind::Segmented {
                        segments: vec![Segment::default(), Segment::default()],
                        selected: None,
                    })
                },
                |_| {},
            )
            .id("control")
            .w(180.)
            .h(24.),
        ),
    );
    let (split, _) = {
        let scene = h.ui.scene.borrow();
        PlaneSplit::compute(&scene, &h.natives.nodes(), &PlaneSplit::default())
    };
    let scene = h.ui.scene.borrow();
    // Over a segment's radio, which only speaks for it.
    assert_eq!(
        split.route(&scene, &h.ui.input, 130., 12.),
        PointerRoute::Native(node)
    );
    assert_eq!(
        split.route(&scene, &h.ui.input, 300., 200.),
        PointerRoute::Ui
    );
}
