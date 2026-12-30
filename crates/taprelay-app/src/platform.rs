pub mod administrator;
pub mod bluetooth_worker;
pub mod capture_key;
pub mod desktop;
pub mod foreground_apps;

use anyhow::Result;
pub use foreground_apps::IconPixels;
pub use native::{
    InstanceLock,
    input::{key_name, keyboard_layout},
};
use std::sync::{Arc, Mutex};
use taprelay_core::{
    command::QueuedCommand,
    function::FunctionConfigs,
    input_router::{PhysicalInput, RouteResult, RoutedInput, RouterReason},
    ports::BackendError,
    state::Snapshot,
};
#[cfg(target_os = "macos")]
pub use taprelay_macos as native;
#[cfg(windows)]
pub use taprelay_windows as native;
use tokio::sync::{mpsc, oneshot};

pub trait InputSource {
    fn captures_keyboard_directly(&self) -> bool {
        false
    }
    fn set_capture_cancel_rect(&self, _rect: Option<crate::runtime::CaptureCancelRect>) {}
    fn set_transport_ready(&self, _ready: bool) {}
    fn attach_passthrough(&self, _link: Option<taprelay_core::passthrough::InputLink>) {}
    fn passthrough_error(&self) -> Option<String> {
        None
    }
    fn is_finished(&self) -> bool;
    fn configure(
        &self,
        functions: &FunctionConfigs,
        mappings: &[taprelay_core::mapping::CustomMapping],
        rules: &taprelay_core::foreground_app::ForegroundAppRules,
        listening: bool,
        recording: bool,
        revision: u64,
    ) -> RouteResult;
    fn terminate(&self, reason: RouterReason) -> RouteResult;
    fn replay(&self, input: PhysicalInput) -> Result<()>;
    fn failure(&self) -> Option<String> {
        None
    }
}
pub trait Transport {
    fn stop_and_wait(&mut self) -> Result<()> {
        Ok(())
    }
    fn input_link(&self) -> Option<taprelay_core::passthrough::InputLink> {
        None
    }
    fn snapshot(&mut self) -> Option<Snapshot>;
    fn is_finished(&self) -> bool {
        false
    }
    fn refresh(&self) -> Result<()>;
    fn restart(&self) -> Result<u64>;
    fn resume(&self) -> Result<u64> {
        self.restart()
    }
    fn select(&self, id: String) -> Result<u64>;
    fn pair(&self, _id: String) -> Result<()> {
        anyhow::bail!("Pairing handoff unavailable")
    }
    fn disconnect(&self) -> Result<u64> {
        anyhow::bail!("Disconnect unavailable")
    }
    fn invalidate(&self);
    fn send(&self, command: QueuedCommand) -> Result<oneshot::Receiver<Result<(), BackendError>>>;
}
impl InputSource for native::input::InputHandle {
    fn captures_keyboard_directly(&self) -> bool {
        true
    }
    fn set_capture_cancel_rect(&self, rect: Option<crate::runtime::CaptureCancelRect>) {
        self.set_capture_cancel_rect(rect.map(crate::runtime::CaptureCancelRect::as_tuple));
    }
    #[cfg(target_os = "macos")]
    fn set_transport_ready(&self, ready: bool) {
        self.set_transport_ready(ready);
    }
    fn attach_passthrough(&self, link: Option<taprelay_core::passthrough::InputLink>) {
        self.attach_passthrough(link);
    }
    fn passthrough_error(&self) -> Option<String> {
        self.passthrough_error()
    }
    fn is_finished(&self) -> bool {
        self.is_finished()
    }
    fn configure(
        &self,
        functions: &FunctionConfigs,
        mappings: &[taprelay_core::mapping::CustomMapping],
        rules: &taprelay_core::foreground_app::ForegroundAppRules,
        listening: bool,
        recording: bool,
        revision: u64,
    ) -> RouteResult {
        self.configure(functions, mappings, rules, listening, recording, revision)
    }
    fn terminate(&self, reason: RouterReason) -> RouteResult {
        self.terminate(reason)
    }
    fn replay(&self, input: PhysicalInput) -> Result<()> {
        Ok(self.replay(input)?)
    }
    fn failure(&self) -> Option<String> {
        self.failure()
    }
}

pub type SharedCancelRect = Arc<Mutex<Option<(i32, i32, i32, i32)>>>;

pub fn input(sender: mpsc::Sender<RoutedInput>) -> Result<Box<dyn InputSource>> {
    input_with_cancel_rect(sender, SharedCancelRect::default())
}

pub fn input_with_cancel_rect(
    sender: mpsc::Sender<RoutedInput>,
    cancel_rect: SharedCancelRect,
) -> Result<Box<dyn InputSource>> {
    Ok(Box::new(
        native::input::InputHandle::start_with_cancel_rect(sender, cancel_rect)?,
    ))
}
pub fn transport(remembered: Option<taprelay_core::state::Target>) -> Result<Box<dyn Transport>> {
    Ok(Box::new(bluetooth_worker::Handle::start(remembered)?))
}
