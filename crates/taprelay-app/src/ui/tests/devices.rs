use std::time::Duration;

use crate::presenter::{controller::Shell, presentation::DeviceRow};
use nsh_core::{
    geometry::{point, px},
    prelude::set_clipboard_text,
};
use taprelay_core::{
    devices::{AdapterState, Availability, DiscoveryState},
    state::{Knowledge, Target},
};

use super::support::{
    open, open_sized, open_with_transport,
    receiver::{Call, Receiver},
};

#[test]
fn receiver_page_and_setup_step_copy_connection_diagnostics() {
    let mut session = open();
    session.app.pause_clock().unwrap();

    for mode in [2, 1] {
        session.handle.update(false, move |_, ui| {
            ui.mode = mode;
            ui.page = 2;
            ui.wizard_page = 2;
        });
        session
            .handle
            .with(|_| drop(set_clipboard_text("before".to_owned())));
        session.app.run_for(Duration::ZERO).unwrap();

        session.app.press("id:receiver-more").unwrap();
        session.app.run_for(Duration::ZERO).unwrap();

        let copy_node = session
            .app
            .screen()
            .accessibility(Some("id:copy-connection-diagnostics"))
            .unwrap()
            .unwrap();
        assert_eq!(copy_node.label.as_deref(), Some("Copy diagnostics"));

        session.app.press("id:copy-connection-diagnostics").unwrap();
        session.app.run_for(Duration::ZERO).unwrap();
        let report = session
            .app
            .screen()
            .clipboard()
            .expect("diagnostics must be copied to clipboard");
        assert!(report.starts_with("TapRelay "));
        assert!(report.contains("service published: true"));
    }
}

#[test]
fn list_scrollbars_stay_aligned_with_the_viewport_while_content_scrolls() {
    let mut session = open_sized(900., 500.);
    session.settle();
    session.app.pause_clock().unwrap();
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();

    session.handle.update(false, |_, ui| {
        ui.paired_devices = (0..20)
            .map(|index| DeviceRow {
                id: index.to_string(),
                name: format!("Tablet {index}"),
                ..Default::default()
            })
            .collect();
    });
    session.app.run_for(Duration::ZERO).unwrap();

    for (page, region, first_item) in [
        (2, "id:devices", "id:receiver-row-0"),
        (3, "id:settings", "id:theme-0"),
    ] {
        session.handle.update(false, move |_, ui| {
            ui.page = page;
        });
        session.app.run_for(Duration::ZERO).unwrap();

        let viewport = session.app.screen().layout(region).unwrap().unwrap().bounds;
        let initial_y = session
            .app
            .screen()
            .layout(first_item)
            .unwrap()
            .unwrap()
            .bounds
            .origin
            .y
            .0;

        for delta in [120., 10000., -10000.] {
            session
                .app
                .wheel(region, point(px(0.0), px(delta)))
                .unwrap();

            let current_region = session.app.screen().layout(region).unwrap().unwrap().bounds;
            assert_eq!(current_region, viewport);

            let header = session
                .app
                .screen()
                .layout("id:page-header")
                .unwrap()
                .unwrap()
                .bounds;
            assert!(header.origin.y.0 + header.size.height.0 <= viewport.origin.y.0 + 0.5);

            let item_y = session
                .app
                .screen()
                .layout(first_item)
                .unwrap()
                .unwrap()
                .bounds
                .origin
                .y
                .0;
            if delta > 0.0 {
                assert!(item_y < initial_y);
            } else {
                assert!((item_y - initial_y).abs() < 0.5);
            }
        }
    }
}

#[test]
fn receiver_errors_and_connection_instructions_are_visible_without_hover() {
    let receiver = Receiver::new();
    receiver.state.lock().unwrap().targets[0].subscribed = Knowledge::No;
    let mut session = open_with_transport(900., 500., Some(Box::new(receiver.clone())));
    session.app.press("id:0-3").unwrap();
    session.settle();
    assert_eq!(session.app.screen().matches("id:device-tablet"), Ok(false));
    let hint = session
        .app
        .screen()
        .match_texts("id:receiver-waiting-hint")
        .unwrap()
        .join("");
    assert!(hint.contains("Bluetooth settings"), "{hint}");

    {
        let mut state = receiver.state.lock().unwrap();
        state.targets.clear();
        state.discovery = DiscoveryState::Failed;
    }
    session.wait_until(|_, ui| ui.paired_devices.is_empty());
    for (state, key) in [
        (AdapterState::Available, "receiver.scan.failed"),
        (AdapterState::Disabled, "receiver.adapter.off"),
    ] {
        receiver.state.lock().unwrap().adapter_state = state;
        let expected = crate::i18n::tr("en", key);
        session.wait_until(move |_, ui| ui.discovery_status == expected);
        let text = session
            .app
            .screen()
            .match_texts("id:receiver-empty")
            .unwrap()
            .join("");
        assert_eq!(text, crate::i18n::tr("en", key));
    }
}

#[test]
fn device_controls_route_identity_reject_unavailable_and_disconnect() {
    let receiver = Receiver::new();
    {
        let mut state = receiver.state.lock().unwrap();
        state.targets.push(Target {
            id: "offline".into(),
            name: "Offline".into(),
            pairing: Knowledge::Yes,
            availability: Availability::Unavailable,
            ..Default::default()
        });
    }

    let mut session = open_with_transport(900., 500., Some(Box::new(receiver.clone())));
    session.app.press("id:0-3").unwrap();
    session.settle();

    assert_eq!(session.app.screen().matches("id:device-offline"), Ok(false));
    let offline_status = session
        .app
        .screen()
        .match_texts("id:receiver-status-offline")
        .unwrap()
        .join("");
    assert_eq!(
        offline_status,
        crate::i18n::tr("en", "receiver.device.missing")
    );
    assert!(receiver.calls.lock().unwrap().is_empty());
    assert!(
        session
            .handle
            .read(|controller, _| controller.runtime.state.selected.is_none())
    );

    session.app.press("id:receiver-refresh").unwrap();
    session.settle();

    session.app.press("id:receiver-settings").unwrap();
    assert!(session.handle.read(|controller, _| {
        matches!(
            controller.desktop,
            Shell::Headless {
                bluetooth_settings_opened: true,
                ..
            }
        )
    }));
    session.settle();

    session.app.press("id:device-tablet").unwrap();
    session.settle();
    assert_eq!(
        *receiver.calls.lock().unwrap(),
        [Call::Refresh, Call::Select("tablet".into())]
    );

    receiver.connected();
    session.wait_until(|_, ui| ui.ready);
    assert_eq!(
        session.app.screen().matches("id:receiver-discovery-status"),
        Ok(false)
    );
    assert_eq!(
        session
            .app
            .screen()
            .match_texts("id:receiver-status-tablet")
            .unwrap()
            .join(""),
        crate::i18n::tr("en", "receiver.selected")
    );
    receiver.state.lock().unwrap().ready = false;
    session.wait_until(|_, ui| !ui.ready);
    assert_eq!(
        session
            .app
            .screen()
            .match_texts("id:receiver-status-tablet")
            .unwrap()
            .join(""),
        crate::i18n::tr("en", "receiver.synchronizing")
    );
    receiver.connected();
    session.wait_until(|_, ui| ui.ready);

    let tablet_label = session
        .app
        .screen()
        .accessibility(Some("id:device-tablet"))
        .unwrap()
        .unwrap()
        .label
        .unwrap();
    assert!(tablet_label.contains("Tablet"));
    assert_eq!(
        session
            .handle
            .read(|controller, _| controller.runtime.state.selected.clone()),
        Some("tablet".to_owned())
    );

    session.app.press("id:device-tablet").unwrap();
    session.settle();
    assert!(!session.handle.read(|_, ui| ui.ready));

    let tablet_after = session
        .app
        .screen()
        .accessibility(Some("id:device-tablet"))
        .unwrap()
        .unwrap()
        .label
        .unwrap();
    assert!(tablet_after.contains("Tablet"));

    session.settle();
    assert_eq!(
        *receiver.calls.lock().unwrap(),
        [
            Call::Refresh,
            Call::Select("tablet".into()),
            Call::Disconnect,
        ]
    );
}

#[test]
fn paired_devices_group_active_above_available_above_other() {
    let mut session = open_sized(960., 700.);
    session.settle();
    session.app.pause_clock().unwrap();

    session.handle.update(false, |_, ui| {
        ui.page = 2;
        ui.paired_devices = vec![
            DeviceRow {
                id: "alpha-waiting".into(),
                name: "Alpha Waiting".into(),
                detail: "Open Bluetooth settings on the receiver and connect to this PC.".into(),
                selected: false,
                action: String::new(),
                action_label: "Waiting".into(),
                enabled: false,
                paired: true,
                device_kind: "computer".into(),
                status: "paired".into(),
            },
            DeviceRow {
                id: "middle-available".into(),
                name: "Middle Ready".into(),
                detail: "Bluetooth connected".into(),
                selected: false,
                action: "device".into(),
                action_label: "Use device".into(),
                enabled: true,
                paired: true,
                device_kind: "phone".into(),
                status: "linked".into(),
            },
            DeviceRow {
                id: "zeta-active".into(),
                name: "Zeta Active".into(),
                detail: "Current receiver".into(),
                selected: true,
                action: "disconnect-device".into(),
                action_label: "Stop using".into(),
                enabled: true,
                paired: true,
                device_kind: "tablet".into(),
                status: "ready".into(),
            },
        ];
    });
    session.app.run_for(Duration::ZERO).unwrap();

    let row_y = |id: &str| {
        session
            .app
            .screen()
            .layout(id)
            .unwrap()
            .unwrap()
            .bounds
            .origin
            .y
            .0
    };
    let active_y = row_y("id:receiver-row-zeta-active");
    let available_y = row_y("id:receiver-row-middle-available");
    let waiting_y = row_y("id:receiver-row-alpha-waiting");
    assert!(
        active_y < available_y && available_y < waiting_y,
        "expected active ({active_y}) < available ({available_y}) < waiting ({waiting_y})"
    );
}
