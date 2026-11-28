use taprelay_core::state::Snapshot;

pub(in crate::gui) fn connection_report(state: &Snapshot) -> String {
    let receiver = match state.selected_target() {
        Some(target) => format!(
            "selected; pairing: {:?}; link: {:?}; HID subscription: {:?}",
            target.pairing, target.link, target.subscribed
        ),
        None if state.selected.is_some() => "selected, not resolved".into(),
        None => "none selected".into(),
    };
    format!(
        "TapRelay {} ({}, {})\n\
         Bluetooth: {:?}; peripheral mode confirmed: {}; discovery: {:?}\n\
         HID profile: {:?}; service published: {}; paused: {}; advertising: {}\n\
         Receiver: {receiver}\n\
         Activity: {:?}; ready: {}; HID suspended: {}\n\
         Local input listener running: {}",
        crate::constants::VERSION,
        std::env::consts::OS,
        std::env::consts::ARCH,
        state.adapter_state,
        state.peripheral,
        state.discovery,
        state.hid_profile,
        state.service,
        state.service_paused,
        state.broadcasting,
        state.activity,
        state.ready,
        state.hid_suspended,
        state.input,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use taprelay_core::{
        devices::AdapterState,
        state::{Knowledge, Target, TransportActivity},
    };

    #[test]
    fn connection_report_contains_only_shareable_fields() {
        let mut state = Snapshot {
            adapter_state: AdapterState::Available,
            peripheral: true,
            service: true,
            broadcasting: true,
            input: true,
            activity: TransportActivity::Synchronizing,
            selected: Some("private-alias".into()),
            targets: vec![Target {
                id: "private-endpoint".into(),
                aliases: vec!["private-alias".into()],
                identity: vec!["AA:BB:CC:DD:EE:FF".into()],
                name: "Personal tablet".into(),
                pairing: Knowledge::Yes,
                link: Knowledge::Yes,
                subscribed: Knowledge::Unknown,
                ..Default::default()
            }],
            last_error: Some(r"Failed at C:\Users\Alice\input".into()),
            ..Default::default()
        };
        let expected = format!(
            "TapRelay {} ({}, {})\nBluetooth: Available; peripheral mode confirmed: true; discovery: Idle\nHID profile: MediaOnly; service published: true; paused: false; advertising: true\nReceiver: selected; pairing: Yes; link: Yes; HID subscription: Unknown\nActivity: Synchronizing; ready: false; HID suspended: false\nLocal input listener running: true",
            crate::constants::VERSION,
            std::env::consts::OS,
            std::env::consts::ARCH,
        );
        assert_eq!(connection_report(&state), expected);
        state.input = false;
        state.targets.clear();
        let unresolved = connection_report(&state);
        assert!(unresolved.contains("Local input listener running: false"));
        assert!(unresolved.contains("Receiver: selected, not resolved"));
        assert!(!unresolved.contains("private-alias"));
        state.selected = None;
        assert!(connection_report(&state).contains("Receiver: none selected"));
    }
}
