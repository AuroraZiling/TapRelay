use std::{
    collections::{BTreeSet, HashMap},
    sync::{Arc, Mutex},
    time::Duration,
};

use nsh_core::{AccessibilityRole, LiveRegion, MountItem, NodeId, ViewProps, prelude::*};
use nsh_engine::EngineConfig;
use nsh_testing::{Headless, windowed_root};

use crate::{
    ActionAlert, Button, CaptureButton, FeedbackToast, IconName, ModalCard, ProgressToast,
    ScopeOption, ScopePicker, SearchableOption, SearchableSelect, SegmentOption, SegmentedControl,
    ToastController, ToastHost, app_icon_src, filter_searchable_options, raster_image_from_rgba,
    ripple_ring_spec, theme_tokens, toggle_scope_selection,
};

const WAIT_TIMEOUT: Duration = Duration::from_secs(5);

fn start_component<C>() -> (Headless, Arc<Mutex<HashMap<NodeId, ViewProps>>>)
where
    C: Component,
    C::Props: Default,
{
    let seen: Arc<Mutex<HashMap<NodeId, ViewProps>>> = Arc::new(Mutex::new(HashMap::new()));
    let config = EngineConfig {
        viewport: Size::new(px(1100.0), px(720.0)),
        ..EngineConfig::new(windowed_root::<C>().tokens(theme_tokens()))
    };
    let mut app = Headless::start(config).expect("headless engine must start");
    let into = Arc::clone(&seen);
    app.observe(move |_, batch| {
        let mut map = into.lock().unwrap_or_else(|e| e.into_inner());
        for item in &batch.items {
            match item {
                MountItem::ViewProps { id, props } => {
                    map.insert(*id, (**props).clone());
                }
                MountItem::AccessibilityLabel { id, label } => {
                    if let Some(existing) = map.get_mut(id) {
                        existing.accessibility.label = label.clone();
                    }
                }
                MountItem::Remove { id } | MountItem::Delete { id } => {
                    map.remove(id);
                }
                _ => {}
            }
        }
    });
    (app, seen)
}

#[test]
fn all_53_vendored_svg_icons_and_raster_helpers_are_valid() {
    assert_eq!(IconName::ALL.len(), 53);
    let unique: BTreeSet<IconName> = IconName::ALL.into_iter().collect();
    assert_eq!(unique.len(), 53);

    for name in IconName::ALL {
        let markup = name.svg_markup();
        assert!(markup.contains("<svg"), "{name:?} must contain <svg");
        assert!(
            !markup.contains("fill=\"#000000\""),
            "{name:?} must use currentColor rather than hardcoded #000000"
        );
        assert!(!name.image_src().is_empty());
    }

    assert!(!app_icon_src(24.0).is_empty());
    assert!(!app_icon_src(px(40.0)).is_empty());
    let sample_rgba = vec![255u8; 4 * 4 * 4];
    assert!(!raster_image_from_rgba(4, 4, sample_rgba).is_empty());
}

#[component]
fn ScopePickerHarness() -> impl IntoElement {
    let options = vec![
        ScopeOption::all_apps("All apps"),
        ScopeOption::group("browsers", "Browsers"),
        ScopeOption::group("editors", "Editors"),
        ScopeOption::group("games", "Games"),
    ];
    let selected = signal(BTreeSet::from([String::new()]));

    view()
        .p(rems(1.5))
        .gap(rems(1.0))
        .child(text(move || {
            let ids: Vec<String> = selected
                .get()
                .into_iter()
                .map(|s| if s.is_empty() { "<all>".to_string() } else { s })
                .collect();
            format!("Selected: {}", ids.join(","))
        }))
        .child(
            ScopePicker::new(options.clone(), selected)
                .visible_limit(1)
                .accessibility_label("Inline scope")
                .trigger_test_id("scope-inline")
                .width(rems(16.0))
                .on_change(move |next| selected.set(next.clone())),
        )
        .child(
            ScopePicker::new(options, selected)
                .visible_limit(2)
                .accessibility_label("Dialog scope")
                .trigger_test_id("scope-dialog")
                .width(rems(20.0))
                .on_change(move |next| selected.set(next.clone())),
        )
}

#[test]
fn scope_picker_enforces_mutual_exclusion_and_tag_overflow_in_headless() {
    let initial = BTreeSet::from([String::new()]);
    let one = toggle_scope_selection(&initial, "browsers");
    assert_eq!(one, BTreeSet::from(["browsers".to_string()]));
    let two = toggle_scope_selection(&one, "editors");
    assert_eq!(
        two,
        BTreeSet::from(["browsers".to_string(), "editors".to_string()])
    );
    let back_to_all = toggle_scope_selection(&two, "");
    assert_eq!(back_to_all, BTreeSet::from([String::new()]));
    let fallback_to_all = toggle_scope_selection(&one, "browsers");
    assert_eq!(fallback_to_all, BTreeSet::from([String::new()]));

    let (mut app, _) = start_component::<ScopePickerHarness>();
    app.wait_for("text:Selected: <all>").unwrap();

    app.press("id:scope-inline").unwrap();
    app.wait_for("role:menuitemcheckbox[Browsers]").unwrap();
    app.press("role:menuitemcheckbox[Browsers]").unwrap();
    app.wait_for("text:Selected: browsers").unwrap();

    app.press("role:menuitemcheckbox[Editors]").unwrap();
    app.wait_for("text:Selected: browsers,editors").unwrap();
    app.wait_for("text:+1").unwrap();

    app.press("role:menuitemcheckbox[Games]").unwrap();
    app.wait_for("text:Selected: browsers,editors,games")
        .unwrap();
    app.wait_for("text:+2").unwrap();
    app.wait_for("text:+1").unwrap();

    app.press("role:menuitemcheckbox[All apps]").unwrap();
    app.wait_for("text:Selected: <all>").unwrap();
    app.wait_for_gone("text:+2", WAIT_TIMEOUT).unwrap();
}

#[component]
fn SearchableSelectHarness() -> impl IntoElement {
    let options = vec![
        SearchableOption::new("mouse_left", "Left Click")
            .category("Mouse")
            .icon(IconName::Mouse),
        SearchableOption::new("mouse_right", "Right Click")
            .category("Mouse")
            .icon(IconName::Mouse),
        SearchableOption::new("key_enter", "Enter Key")
            .category("Keyboard")
            .icon(IconName::Keyboard),
        SearchableOption::new("key_space", "Space Bar")
            .category("Keyboard")
            .icon(IconName::Keyboard),
    ];
    let chosen = signal::<Option<SharedString>>(None);

    view()
        .p(rems(1.5))
        .gap(rems(1.0))
        .child(text(move || {
            format!("Output: {}", chosen.get().as_deref().unwrap_or("<none>"))
        }))
        .child(
            SearchableSelect::new(options, chosen)
                .placeholder("Choose output")
                .search_placeholder("Search outputs")
                .empty_message("No matching outputs")
                .accessibility_label("Mapped output")
                .search_test_id("output-search")
                .width(rems(18.0))
                .on_change(move |val| chosen.set(Some(val.clone()))),
        )
}

#[test]
fn searchable_select_filters_by_category_and_label_in_headless() {
    let sample = vec![
        SearchableOption::new("m1", "Left Click").category("Mouse"),
        SearchableOption::new("k1", "Space Bar").category("Keyboard"),
    ];
    assert_eq!(filter_searchable_options(&sample, "mouse").len(), 1);
    assert_eq!(filter_searchable_options(&sample, "SPACE").len(), 1);
    assert_eq!(
        filter_searchable_options(&sample, "keyboard space").len(),
        1
    );
    assert_eq!(filter_searchable_options(&sample, "mouse left").len(), 1);
    assert!(filter_searchable_options(&sample, "unmatched").is_empty());

    let (mut app, _) = start_component::<SearchableSelectHarness>();
    app.wait_for("text:Output: <none>").unwrap();

    app.press("role:combobox").unwrap();
    app.wait_for("id:output-search").unwrap();

    app.type_text("id:output-search", "Mouse").unwrap();
    app.wait_for("text:Left Click").unwrap();
    app.wait_for_gone("text:Space Bar", WAIT_TIMEOUT).unwrap();

    app.type_text("id:output-search", "zzzz").unwrap();
    app.wait_for("text:No matching outputs").unwrap();

    app.press_key("escape").unwrap();
    app.wait_for_gone("role:listbox", WAIT_TIMEOUT).unwrap();
    app.press("role:combobox").unwrap();
    app.wait_for("id:output-search").unwrap();
    app.type_text("id:output-search", "Keyboard Space").unwrap();
    app.wait_for("text:Space Bar").unwrap();
    app.press("text:Space Bar").unwrap();
    app.wait_for("text:Output: key_space").unwrap();
}

#[component]
fn AlertAndToastHarness() -> impl IntoElement {
    let elevated = signal(false);
    let toasts = ToastController::new();

    view()
        .p(rems(1.5))
        .gap(rems(1.0))
        .child(text(move || {
            format!(
                "Elevated: {} / Toasts: {}",
                elevated.get(),
                toasts.visible().len()
            )
        }))
        .child(
            ActionAlert::warning("Run as administrator for elevated targets")
                .title("Elevation notice")
                .test_id("admin-alert")
                .action(
                    Button::ghost()
                        .label("Restart elevated")
                        .on_press(move || elevated.set(true)),
                ),
        )
        .child(
            view()
                .flex_row()
                .gap(rems(0.5))
                .child(
                    Button::secondary()
                        .label("Push duplicate feedback")
                        .on_press(move || {
                            toasts.push_feedback(FeedbackToast::info("Saved profile"));
                            toasts.push_feedback(FeedbackToast::info("Saved profile"));
                        }),
                )
                .child(
                    Button::secondary()
                        .label("Show progress")
                        .on_press(move || {
                            toasts.set_progress(Some(ProgressToast::new("Connecting receiver")));
                        }),
                )
                .child(
                    Button::secondary()
                        .label("Clear progress")
                        .on_press(move || toasts.clear_progress()),
                ),
        )
        .child(ToastHost::new(toasts).close_accessibility_label("Dismiss notification"))
}

#[test]
fn action_alert_and_toasts_expose_expected_roles_and_live_regions_in_headless() {
    let (mut app, seen) = start_component::<AlertAndToastHarness>();
    app.wait_for("text:Elevated: false / Toasts: 0").unwrap();

    {
        let props_map = seen.lock().unwrap_or_else(|e| e.into_inner());
        let alert_props = props_map
            .values()
            .find(|p| p.test_id.as_deref() == Some("admin-alert"))
            .expect("admin-alert must be mounted");
        assert_eq!(alert_props.accessibility.role, AccessibilityRole::Alert);
        assert_eq!(alert_props.accessibility.live_region, LiveRegion::Assertive);
        assert_eq!(
            alert_props.accessibility.label.as_deref(),
            Some("Elevation notice: Run as administrator for elevated targets")
        );
    }

    app.press("Restart elevated").unwrap();
    app.wait_for("text:Elevated: true / Toasts: 0").unwrap();

    app.press("Push duplicate feedback").unwrap();
    app.wait_for("text:Elevated: true / Toasts: 1").unwrap();
    app.wait_for("text:Saved profile").unwrap();

    app.press("Show progress").unwrap();
    app.wait_for("text:Elevated: true / Toasts: 2").unwrap();
    app.wait_for("text:Connecting receiver").unwrap();

    {
        let props_map = seen.lock().unwrap_or_else(|e| e.into_inner());
        let status_nodes = props_map
            .values()
            .filter(|p| p.accessibility.role == AccessibilityRole::Status)
            .collect::<Vec<_>>();
        assert_eq!(
            status_nodes.len(),
            2,
            "each visible toast must expose exactly one Status node (no nested duplicate Status)"
        );
        assert!(
            status_nodes
                .iter()
                .all(|p| p.accessibility.live_region == LiveRegion::Polite),
            "every ToastHost Status node must use Polite live region"
        );
    }

    app.press("Clear progress").unwrap();
    app.wait_for_gone("text:Connecting receiver", WAIT_TIMEOUT)
        .unwrap();
}

#[component]
fn ModalAndCaptureHarness() -> impl IntoElement {
    let open = signal(true);
    let capturing = signal(false);
    let has_saved = signal(true);
    let presses = signal(0u32);
    let clears = signal(0u32);
    let cancels = signal(0u32);
    let cancel_root_rect = signal(false);

    view()
        .p(rems(1.5))
        .gap(rems(0.75))
        .child(text(move || {
            format!(
                "Open: {} / Capturing: {} / Saved: {} / Presses: {} / Clears: {} / Cancels: {} / CancelRoot: {}",
                open.get(),
                capturing.get(),
                has_saved.get(),
                presses.get(),
                clears.get(),
                cancels.get(),
                cancel_root_rect.get()
            )
        }))
        .child(
            Button::primary()
                .label("Reopen dialog")
                .on_press(move || open.set(true)),
        )
        .child(ModalCard::host(open, move || {
            ModalCard::new()
                .title("Edit Binding")
                .close_on_escape(move || !capturing.get())
                .close_on_backdrop_press(false)
                .on_cancel(move || open.set(false))
                .child(
                    CaptureButton::new(move || {
                        if capturing.get() {
                            SharedString::from("Press shortcut...")
                        } else if has_saved.get() {
                            SharedString::from("Ctrl + Shift + K")
                        } else {
                            SharedString::from("Add shortcut")
                        }
                    })
                    .recording(capturing)
                    .empty(move || !has_saved.get())
                    .disabled(capturing)
                    .clearable(has_saved)
                    .accessibility_label("Target shortcut")
                    .clear_accessibility_label("Clear shortcut")
                    .cancel_accessibility_label("Cancel capture")
                    .test_id("capture-main")
                    .clear_test_id("capture-clear")
                    .cancel_test_id("capture-cancel")
                    .on_press(move || {
                        presses.update(|n| *n += 1);
                        capturing.set(true);
                    })
                    .on_clear(move || {
                        clears.update(|n| *n += 1);
                        has_saved.set(false);
                    })
                    .on_cancel(move || {
                        cancels.update(|n| *n += 1);
                        capturing.set(false);
                    })
                    .on_cancel_layout(move |bounds| match bounds {
                        Some(b) => {
                            if b.origin.x > px(10.0)
                                && b.origin.y > px(10.0)
                                && b.size.width > px(0.0)
                                && b.size.height > px(0.0)
                            {
                                cancel_root_rect.set(true);
                            }
                        }
                        None => cancel_root_rect.set(false),
                    }),
                )
                .footer(
                    Button::secondary()
                        .label("Stop capture")
                        .on_press(move || capturing.set(false)),
                )
        }))
}

#[test]
fn modal_card_escape_lock_and_capture_button_clear_isolation_work_in_headless() {
    let (mut app, _) = start_component::<ModalAndCaptureHarness>();
    app.wait_for("text:Edit Binding").unwrap();
    app.wait_for(
        "text:Open: true / Capturing: false / Saved: true / Presses: 0 / Clears: 0 / Cancels: 0 / CancelRoot: true",
    )
    .unwrap();

    app.press("id:capture-main").unwrap();
    app.wait_for(
        "text:Open: true / Capturing: true / Saved: true / Presses: 1 / Clears: 0 / Cancels: 0 / CancelRoot: true",
    )
    .unwrap();
    app.press("id:capture-main").unwrap();
    app.wait_for(
        "text:Open: true / Capturing: true / Saved: true / Presses: 1 / Clears: 0 / Cancels: 0 / CancelRoot: true",
    )
    .unwrap();

    app.press_key("escape").unwrap();
    app.wait_for("text:Edit Binding").unwrap();

    app.press("id:capture-cancel").unwrap();
    app.wait_for(
        "text:Open: true / Capturing: false / Saved: true / Presses: 1 / Clears: 0 / Cancels: 1 / CancelRoot: true",
    )
    .unwrap();

    app.press("id:capture-clear").unwrap();
    app.wait_for(
        "text:Open: true / Capturing: false / Saved: false / Presses: 1 / Clears: 1 / Cancels: 1 / CancelRoot: false",
    )
    .unwrap();

    app.press("id:capture-main").unwrap();
    app.wait_for(
        "text:Open: true / Capturing: true / Saved: false / Presses: 2 / Clears: 1 / Cancels: 1 / CancelRoot: true",
    )
    .unwrap();
    app.press("id:capture-cancel").unwrap();
    app.wait_for(
        "text:Open: true / Capturing: false / Saved: false / Presses: 2 / Clears: 1 / Cancels: 2 / CancelRoot: false",
    )
    .unwrap();

    app.press_key("escape").unwrap();
    app.wait_for_gone("text:Edit Binding", WAIT_TIMEOUT)
        .unwrap();
    app.wait_for(
        "text:Open: false / Capturing: false / Saved: false / Presses: 2 / Clears: 1 / Cancels: 2 / CancelRoot: false",
    )
    .unwrap();
    app.press("text:Reopen dialog").unwrap();
    app.wait_for("text:Edit Binding").unwrap();
}

#[component]
fn SegmentedHarness() -> impl IntoElement {
    let mode = signal("system");
    view()
        .p(rems(1.5))
        .gap(rems(0.75))
        .child(text(move || format!("Theme: {}", mode.get())))
        .child(
            SegmentedControl::new(
                mode,
                [
                    SegmentOption::new("system", "System").icon(IconName::Monitor),
                    SegmentOption::new("light", "Light").icon(IconName::Sun),
                    SegmentOption::new("dark", "Dark").icon(IconName::Moon),
                ],
            )
            .accessibility_label("Appearance")
            .on_change(move |next| mode.set(*next)),
        )
}

#[test]
fn segmented_control_and_ripple_math_behave_as_specified() {
    let start = ripple_ring_spec(0.0, size(px(300.0), px(400.0)));
    assert!((start.diameter.0 - 10.0).abs() < 1e-4);
    assert!((start.opacity - 0.45).abs() < 1e-4);

    let end = ripple_ring_spec(1.0, size(px(300.0), px(400.0)));
    assert!((end.diameter.0 - 1000.0).abs() < 1e-3);
    assert!(end.opacity.abs() < 1e-6);

    let (mut app, _) = start_component::<SegmentedHarness>();
    app.wait_for("text:Theme: system").unwrap();
    app.press("Dark").unwrap();
    app.wait_for("text:Theme: dark").unwrap();
    app.press("Light").unwrap();
    app.wait_for("text:Theme: light").unwrap();
}
