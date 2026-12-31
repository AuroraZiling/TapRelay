pub mod diagnostics;
pub mod input;
pub mod receiver;
pub mod startup;
pub mod updates;

use crate::config::Geometry;
use taprelay_core::input::InputCode;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShortcutItem {
    pub text: String,
    pub keys: Vec<String>,
    pub slot: i32,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BindingCaptureState {
    pub function_id: String,
    pub slot: i32,
    pub text: String,
    pub error: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FunctionBindingRow {
    pub id: String,
    pub label: String,
    pub action: String,
    pub hold: String,
    pub enabled: bool,
    pub pending: bool,
    pub shortcuts: Vec<ShortcutItem>,
    pub scope_label: String,
    pub scope_editable: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForegroundAppGroupRow {
    pub id: String,
    pub name: String,
    pub count: i32,
    pub count_label: String,
    pub bindings: String,
    pub binding_items: Vec<String>,
    pub foreground_apps: Vec<ForegroundAppRow>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForegroundAppRow {
    pub path: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForegroundAppScopeOption {
    pub id: String,
    pub name: String,
    pub checked: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BindingRow {
    pub id: String,
    pub text: String,
    pub scope: String,
    pub hold: String,
    pub output: Vec<String>,
    pub keys: Vec<String>,
    pub enabled: bool,
    pub function_name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeviceRow {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub selected: bool,
    pub action: String,
    pub action_label: String,
    pub enabled: bool,
    pub paired: bool,
    pub device_kind: String,
    pub status: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CheckRow {
    pub title: String,
    pub state: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MappingRow {
    pub id: String,
    pub name: String,
    pub input: Vec<Vec<String>>,
    pub output: Vec<String>,
    pub scope: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MappingInput {
    pub keys: Vec<String>,
    pub primary: InputCode,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MappingOutputOption {
    pub label: String,
    pub value: String,
    pub primary: Option<InputCode>,
    pub category: String,
}

impl MappingOutputOption {
    pub fn is_mouse(&self) -> bool {
        matches!(self.primary, Some(InputCode::Mouse(_)))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bindings {
    pub rows: Vec<FunctionBindingRow>,
    pub capture: BindingCaptureState,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Groups {
    pub scope_function: String,
    pub scope_options: Vec<ForegroundAppScopeOption>,
    pub icon_revision: i32,
    pub groups: Vec<ForegroundAppGroupRow>,
    pub foreground_apps: Vec<ForegroundAppRow>,
    pub running: Vec<ForegroundAppRow>,
    pub busy: bool,
    pub saving: bool,
    pub editor_open: bool,
    pub selected_id: String,
    pub selected_name: String,
    pub error: String,
    pub form_error: String,
    pub deletion_warning: String,
    pub delete_target_id: String,
    pub confirming_delete: bool,
    pub choosing_running: bool,
    pub focus_request: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mapping {
    pub rows: Vec<MappingRow>,
    pub open: bool,
    pub editor: bool,
    pub new_mapping: bool,
    pub focus_request: i32,
    pub leave_focus_request: i32,
    pub busy: bool,
    pub saving: bool,
    pub name: String,
    pub inputs: Vec<MappingInput>,
    pub output_options: Vec<MappingOutputOption>,
    pub selected_output: MappingOutputOption,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
    pub scopes: Vec<ForegroundAppScopeOption>,
    pub scope_label: String,
    pub input_error: String,
    pub capture_error: String,
    pub error: String,
    pub conflict_slot: Option<usize>,
    pub capture_text: String,
    pub capture_slot: i32,
    pub leave_open: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChoiceOption {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowCommand {
    Show,
    Hide,
    Quit,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Presentation {
    pub capabilities: crate::platform::desktop::Capabilities,
    pub mode: i32,
    pub page: i32,
    pub wizard_page: i32,
    pub bindings: Vec<BindingRow>,
    pub capture_keys: Vec<String>,
    pub checks: Vec<CheckRow>,
    pub listening: bool,
    pub passthrough: bool,
    pub ready: bool,
    pub receiver_next_allowed: bool,
    pub discovery_status: String,
    pub adapter_label: String,
    pub scanning: bool,
    pub paired_devices: Vec<DeviceRow>,
    pub bluetooth_available: bool,
    pub busy: bool,
    pub elevated: bool,
    pub input_permissions_ready: bool,
    pub input_permissions: crate::platform::desktop::InputPermissions,
    pub bluetooth_permission: crate::platform::desktop::BluetoothPermission,
    pub device_name: String,
    pub device_selected: bool,
    pub stage: String,
    pub stage_detail: String,
    pub problem: String,
    pub problem_retry_allowed: bool,
    pub problem_busy: bool,
    pub input_count: u64,
    pub play_pause_count: u64,
    pub progress_message: String,
    pub state_color: i32,
    pub app_directory: String,
    pub app_version: String,
    pub auto_check_updates: bool,
    pub update_status: updates::UpdateStatus,
    pub update_offer: Option<updates::UpdateOffer>,
    pub update_dialog_open: bool,
    pub auto_listen: bool,
    pub passthrough_overlay: bool,
    pub passthrough_reverse_scroll: bool,
    pub passthrough_mouse_report_rate: i32,
    pub auto_start: bool,
    pub auto_start_status: Option<&'static str>,
    pub start_hidden: bool,
    pub close_to_tray: bool,
    pub always_admin: bool,
    pub notifications: bool,
    pub notification_permission: crate::platform::desktop::NotificationPermission,
    pub connection_wait_warning: bool,
    pub theme_choice: i32,
    pub language_choice: i32,
    pub language_options: Vec<ChoiceOption>,
    pub binding: Bindings,
    pub groups: Groups,
    pub mapping: Mapping,
    pub locale: String,
    pub dark: bool,
    pub geometry: Geometry,
    pub window_command: Option<WindowCommand>,
    pub overlay_background: [u8; 3],
    pub overlay_foreground: [u8; 3],
}
