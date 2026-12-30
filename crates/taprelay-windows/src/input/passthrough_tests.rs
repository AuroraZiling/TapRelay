use super::*;
use std::sync::{atomic::AtomicU64, mpsc::Receiver};
use taprelay_core::{
    function::{FunctionId, ModifierSet, Shortcut, default_configs},
    mapping::{CustomMapping, MappingOutput},
    passthrough::Packet,
};

const TOGGLE: FunctionId = FunctionId::AppTogglePassthrough;
const F8: u8 = 0x77;

struct PendingCapture {
    configs: FunctionConfigs,
    link: InputLink,
    packets: Receiver<Packet>,
}

impl PendingCapture {
    fn new() -> Self {
        let generation = Arc::new(AtomicU64::new(1));
        let (link, packets) = InputLink::channel(generation.clone());
        link.set_mapping_profile(true);
        link.set_profile_available(true);
        PASSTHROUGH.with(|slot| *slot.borrow_mut() = Some(link.clone()));
        POLICY.with(|slot| *slot.borrow_mut() = Some(HookPolicy::new()));
        let mut configs = default_configs();
        let toggle = configs.get_mut(&TOGGLE).unwrap();
        toggle.enabled = true;
        toggle.shortcuts = vec![Shortcut::keyboard(ModifierSet::empty(), F8)];
        let pending = Self {
            configs,
            link,
            packets,
        };
        pending.configure(false, 1);
        for down in [true, false] {
            assert!(prepare_hook_result(&mut key(F8, down)));
        }
        assert!(pending.link.capture_requested());
        assert!(!pending.link.ready());
        pending.link.suspend();
        pending.link.set_profile_available(false);
        generation.store(2, Ordering::Release);
        pending
    }

    fn configure(&self, recording: bool, revision: u64) {
        let mapping = CustomMapping {
            id: 1,
            name: "Right".into(),
            enabled: true,
            shortcuts: vec![Shortcut::keyboard(ModifierSet::empty(), b'A')],
            output: MappingOutput::Keyboard {
                usage: 0x4f,
                modifiers: 0,
            },
            groups: Default::default(),
        };
        let mut result = POLICY.with(|slot| {
            slot.borrow_mut().as_mut().unwrap().configure(
                &self.configs,
                &[mapping],
                &Default::default(),
                true,
                recording,
                revision,
            )
        });
        assert!(prepare_hook_result(&mut result));
    }

    fn assert_cancelled(&self) {
        assert!(!self.link.capture_requested());
        assert!(self.link.profile_requested());
        self.link.set_ready(self.link.generation());
        assert!(self.link.ready());
        sync_passthrough();
        assert!(!passthrough_active());
        for down in [true, false] {
            let result = key(b'B', down);
            assert!(!result.consume);
            assert!(
                !result
                    .outputs
                    .iter()
                    .any(|o| matches!(o, RoutedOutput::Remote(_)))
            );
        }
        assert!(self.packets.try_recv().is_err());
    }
}

impl Drop for PendingCapture {
    fn drop(&mut self) {
        POLICY.with(|slot| slot.borrow_mut().take());
        PASSTHROUGH.with(|slot| slot.borrow_mut().take());
    }
}

fn key(code: u8, down: bool) -> RouteResult {
    let event = InputEvent {
        code: InputCode::Key(code),
        down,
        captured: Instant::now(),
    };
    POLICY.with(|slot| {
        slot.borrow_mut()
            .as_mut()
            .unwrap()
            .route_edge(event, false, None)
    })
}

#[test]
fn disabling_the_exit_shortcut_cancels_pending_capture_with_mappings() {
    let mut pending = PendingCapture::new();
    pending.configs.get_mut(&TOGGLE).unwrap().enabled = false;
    pending.configure(false, 2);
    pending.assert_cancelled();
}

#[test]
fn removing_the_last_exit_shortcut_cancels_pending_capture_with_mappings() {
    let mut pending = PendingCapture::new();
    pending.configs.get_mut(&TOGGLE).unwrap().shortcuts.clear();
    pending.configure(false, 2);
    pending.assert_cancelled();
}

#[test]
fn recording_cancels_pending_capture_even_if_it_ends_before_reconnection() {
    let pending = PendingCapture::new();
    pending.configure(true, 1);
    assert!(!pending.link.capture_requested());
    pending.configure(false, 1);
    pending.assert_cancelled();
}

#[test]
fn a_usable_exit_shortcut_keeps_the_shared_capture_request() {
    let pending = PendingCapture::new();
    pending.configure(false, 2);
    assert!(pending.link.capture_requested());
}

#[test]
fn a_late_start_without_an_exit_shortcut_is_cancelled_before_native_setup() {
    let mut pending = PendingCapture::new();
    pending.configs.get_mut(&TOGGLE).unwrap().enabled = false;
    pending.configure(false, 2);
    pending.link.set_profile_available(true);
    assert!(pending.link.request_profile());
    start_passthrough();
    assert!(!pending.link.capture_requested());
    assert!(pending.link.take_failure().is_none());
}

#[test]
fn cancelling_pending_capture_still_releases_a_held_mapping() {
    let pending = PendingCapture::new();
    pending.link.set_ready(pending.link.generation());
    assert!(prepare_hook_result(&mut key(b'A', true)));
    let PassthroughEvent::Mapping {
        token, down: true, ..
    } = pending.packets.try_recv().unwrap().event
    else {
        panic!("missing mapping press");
    };
    pending.configure(true, 1);
    let release = pending.packets.try_recv().unwrap();
    assert!(pending.link.accepts(&release));
    assert!(
        matches!(release.event, PassthroughEvent::Mapping { token: t, down: false, .. } if t == token)
    );
    assert!(pending.link.ready());
    assert!(!pending.link.capture_requested());
}
