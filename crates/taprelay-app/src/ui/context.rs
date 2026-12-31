use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt,
    rc::Rc,
    time::Instant,
};

use crate::{
    i18n,
    platform::desktop::{self, DesktopEvent},
    presenter::{
        action::Action,
        controller::Controller,
        presentation::{Presentation, WindowCommand, diagnostics},
    },
    runtime::{CaptureCancelRect, commands::BindingCommand},
};
use nsh_core::{
    LayoutCurve, LayoutTransition,
    element::{ImageSrc, desktop::WindowRef},
    prelude::*,
};
use taprelay_core::{
    function::{self, FunctionId},
    input::{InputCode, InputEvent},
};

use super::{dialogs, toasts, window};

#[derive(Clone)]
pub enum UiCommand {
    CopyDiagnostics,
    App(Action, String),
    Binding(BindingCommand),
    Group(&'static str, String),
    Mapping(&'static str, String),
    Scope(FunctionId, BTreeSet<String>),
    SetGroupDraftName(String),
    SetMappingDraftName(String),
    ToggleSidebar,
    OpenCustomMappings,
    NavigateBack,
    NavigateForward,
}

// `BindingCommand` in `taprelay-app` intentionally omits `Debug`.
impl fmt::Debug for UiCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CopyDiagnostics => f.write_str("CopyDiagnostics"),
            Self::App(action, value) => f.debug_tuple("App").field(action).field(value).finish(),
            Self::Binding(command) => match command {
                BindingCommand::BeginCustomCapture { output, slot, .. } => f
                    .debug_struct("Binding::BeginCustomCapture")
                    .field("output", output)
                    .field("slot", slot)
                    .finish_non_exhaustive(),
                BindingCommand::BeginCapture(target) => f
                    .debug_tuple("Binding::BeginCapture")
                    .field(target)
                    .finish(),
                BindingCommand::BeginFirstPlayPause => f.write_str("Binding::BeginFirstPlayPause"),
                BindingCommand::CancelCapture => f.write_str("Binding::CancelCapture"),
                BindingCommand::DeleteShortcut(target) => f
                    .debug_tuple("Binding::DeleteShortcut")
                    .field(target)
                    .finish(),
                BindingCommand::SetFunctionEnabled { id, enabled } => f
                    .debug_struct("Binding::SetFunctionEnabled")
                    .field("id", id)
                    .field("enabled", enabled)
                    .finish(),
            },
            Self::Group(command, value) => {
                f.debug_tuple("Group").field(command).field(value).finish()
            }
            Self::Mapping(command, value) => f
                .debug_tuple("Mapping")
                .field(command)
                .field(value)
                .finish(),
            Self::Scope(id, groups) => f.debug_tuple("Scope").field(id).field(groups).finish(),
            Self::SetGroupDraftName(name) => {
                f.debug_tuple("SetGroupDraftName").field(name).finish()
            }
            Self::SetMappingDraftName(name) => {
                f.debug_tuple("SetMappingDraftName").field(name).finish()
            }
            Self::ToggleSidebar => f.write_str("ToggleSidebar"),
            Self::OpenCustomMappings => f.write_str("OpenCustomMappings"),
            Self::NavigateBack => f.write_str("NavigateBack"),
            Self::NavigateForward => f.write_str("NavigateForward"),
        }
    }
}

const MAX_NAV_HISTORY: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NavRoute {
    page: i32,
    mappings: bool,
}

impl NavRoute {
    fn from_ui(ui: &Presentation) -> Option<Self> {
        (ui.mode == 2).then_some(Self {
            page: ui.page.clamp(0, 4),
            mappings: ui.page == 1 && ui.mapping.open,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Editor {
    Mapping,
}

impl Editor {
    pub(super) fn visible(ui: &Presentation) -> Option<Self> {
        match (ui.mode, ui.page) {
            (2, 1) if ui.mapping.open && ui.mapping.editor => Some(Self::Mapping),
            _ => None,
        }
    }
}

struct EditorFocus {
    trigger_id: String,
    editing: bool,
}

impl EditorFocus {
    fn new(trigger_id: String) -> Self {
        Self {
            trigger_id,
            editing: true,
        }
    }

    fn take_restore(&mut self, editing: bool, page_visible: bool) -> Option<String> {
        if self.editing && !editing {
            self.editing = false;
            if page_visible {
                return Some(self.trigger_id.clone());
            }
        }
        None
    }
}

struct SharedIconRgba(std::sync::Arc<crate::platform::IconPixels>);

impl AsRef<[u8]> for SharedIconRgba {
    fn as_ref(&self) -> &[u8] {
        &self.0.rgba
    }
}

struct UiState {
    controller: Controller,
    elements: HashMap<String, ElementRef>,
    window_ref: Option<WindowRef>,
    geometry_tracker: window::GeometryTracker,
    window_content_origin: (f32, f32),
    window_scale_factor: f32,
    window_visible: bool,
    cancel_rect_in_window: Option<(f32, f32, f32, f32)>,
    last_dark: Option<bool>,
    last_progress_message: String,
    last_input_count: Option<u64>,
    last_icon_revision: i32,
    last_release_dialog_notes_visible: bool,
    icon_sources: HashMap<String, (std::sync::Arc<crate::platform::IconPixels>, ImageSrc)>,
    group_focus_request: i32,
    mapping_focus_request: i32,
    mapping_editor_focus: Option<EditorFocus>,
    scopes_seeded: bool,
    pending_focus: Option<String>,
    nav_history: Vec<NavRoute>,
    nav_index: usize,
    nav_stepping: bool,
    auto_pump: bool,
    quitting: bool,
    #[cfg(test)]
    icon_src_builds: usize,
}

pub(crate) struct ShutdownStart {
    pub(crate) fatal_error: Option<(String, Option<desktop::ErrorReporter>)>,
}

struct SyncPlan {
    ui: Presentation,
    recording: bool,
    saving_scopes: BTreeSet<FunctionId>,
    scope_assignments: Option<BTreeMap<FunctionId, BTreeSet<String>>>,
    icon_revision: Option<i32>,
    mica_active: bool,
    active_dialog: u8,
    dark_change: Option<bool>,
    feedback_toast: Option<(crate::presenter::feedback::FeedbackKind, String)>,
    progress_change: Option<String>,
    ripple_pulses: u64,
    clear_ripples: bool,
    focus_targets: Vec<String>,
    window_command: Option<WindowCommand>,
    window_ref: Option<WindowRef>,
}

#[derive(Clone)]
pub struct UiContext {
    pub ui: Signal<Presentation>,
    pub recording: Signal<bool>,
    pub saving_scopes: Signal<BTreeSet<FunctionId>>,
    pub scope_assignments: Signal<BTreeMap<FunctionId, BTreeSet<String>>>,
    pub icon_revision: Signal<i32>,
    pub sidebar_collapsed: Signal<bool>,
    pub mica_active: Signal<bool>,
    pub viewport_width: Signal<f32>,
    pub active_dialog: Signal<u8>,
    pub ripples: taprelay_ui::RippleController,
    pub toasts: taprelay_ui::ToastController,
    inner: Rc<RefCell<UiState>>,
}

impl UiContext {
    pub(crate) fn new(mut controller: Controller, geometry: crate::config::Geometry) -> Self {
        let initial_width = geometry.width.max(crate::config::Geometry::MIN_WIDTH);
        let mut initial_ui = Presentation {
            geometry,
            ..Default::default()
        };
        initial_ui.binding.capture.slot = -1;
        initial_ui.mapping.capture_slot = -1;
        controller.sync(&mut initial_ui);
        initial_ui.overlay_background = taprelay_ui::overlay_background_rgb(initial_ui.dark);
        initial_ui.overlay_foreground = taprelay_ui::overlay_foreground_rgb(initial_ui.dark);

        let sidebar_collapsed = controller.runtime.config.options.sidebar_collapsed;
        let is_recording = controller.recording();
        let initial_scopes = controller
            .runtime
            .config
            .foreground_app_rules
            .assignments
            .clone();
        let initial_dialog = dialogs::compute_active_dialog(&initial_ui, &controller);
        let initial_icon_revision = initial_ui.groups.icon_revision;

        let ctx = Self {
            ui: signal(initial_ui),
            recording: signal(is_recording),
            saving_scopes: signal(BTreeSet::new()),
            scope_assignments: signal(initial_scopes),
            icon_revision: signal(initial_icon_revision),
            sidebar_collapsed: signal(sidebar_collapsed),
            mica_active: signal(false),
            viewport_width: signal(initial_width),
            active_dialog: signal(initial_dialog),
            ripples: taprelay_ui::RippleController::new(),
            toasts: taprelay_ui::ToastController::new(),
            inner: Rc::new(RefCell::new(UiState {
                controller,
                elements: HashMap::new(),
                window_ref: None,
                geometry_tracker: window::GeometryTracker::default(),
                window_content_origin: (0.0, 0.0),
                window_scale_factor: 1.0,
                window_visible: true,
                cancel_rect_in_window: None,
                last_dark: None,
                last_progress_message: String::new(),
                last_input_count: None,
                last_icon_revision: initial_icon_revision,
                last_release_dialog_notes_visible: false,
                icon_sources: HashMap::new(),
                group_focus_request: 0,
                mapping_focus_request: 0,
                mapping_editor_focus: None,
                scopes_seeded: true,
                pending_focus: None,
                nav_history: Vec::new(),
                nav_index: 0,
                nav_stepping: false,
                auto_pump: true,
                quitting: false,
                #[cfg(test)]
                icon_src_builds: 0,
            })),
        };
        let plan = ctx.prepare_sync(ctx.ui.get_untracked());
        ctx.apply_sync(plan);
        ctx
    }

    pub(crate) fn attach_window(&self, window_ref: WindowRef) -> bool {
        let mut state = self.inner.borrow_mut();
        state.window_ref = Some(window_ref);
        state.controller.hidden
    }

    pub(crate) fn is_headless(&self) -> bool {
        self.inner.borrow().controller.desktop.is_headless()
    }

    pub(crate) fn is_hidden(&self) -> bool {
        self.inner.borrow().controller.hidden
    }

    pub fn set_auto_pump(&self, enabled: bool) {
        self.inner.borrow_mut().auto_pump = enabled;
    }

    pub(crate) fn auto_pump(&self) -> bool {
        self.inner.borrow().auto_pump
    }

    pub fn with_controller<R>(&self, f: impl FnOnce(&Controller) -> R) -> R {
        let state = self.inner.borrow();
        f(&state.controller)
    }

    pub fn update_controller<R>(
        &self,
        resync: bool,
        f: impl FnOnce(&mut Controller, &mut Presentation) -> R,
    ) -> R {
        let current_scopes = self.scope_assignments.get_untracked();
        let (output, plan) = {
            let mut state = self.inner.borrow_mut();
            let mut ui = self.ui.get_untracked();
            let output = f(&mut state.controller, &mut ui);
            if resync {
                state.controller.sync(&mut ui);
            }
            let plan = Self::build_sync_plan(&mut state, ui, &current_scopes);
            (output, plan)
        };
        self.apply_sync(plan);
        output
    }

    pub(crate) fn sync_geometry_from_state(
        &self,
        win_state: &nsh_core::desktop::WindowState,
    ) -> crate::config::Geometry {
        let mut geometry = self.ui.with_untracked(|u| u.geometry.clone());
        self.inner
            .borrow_mut()
            .geometry_tracker
            .sync_state(win_state, &mut geometry);
        geometry
    }

    #[cfg(test)]
    pub(crate) fn monitor_query_count_for_test(&self) -> usize {
        self.inner.borrow().geometry_tracker.monitor_query_count()
    }

    pub(crate) fn update_window_metrics(
        &self,
        content_origin: (f32, f32),
        scale_factor: f32,
        visible: bool,
        next_geometry: Option<crate::config::Geometry>,
    ) {
        let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        };
        {
            let mut state = self.inner.borrow_mut();
            state.window_content_origin = content_origin;
            state.window_scale_factor = scale;
            state.window_visible = visible;
            if state.controller.recording() {
                if let Some((x, y, w, h)) = state.cancel_rect_in_window {
                    let rect = CaptureCancelRect::for_window_client_points(
                        content_origin,
                        x,
                        y,
                        w,
                        h,
                        scale,
                    );
                    state.controller.set_capture_cancel_rect(Some(rect));
                }
            } else {
                state.cancel_rect_in_window = None;
            }
        }
        if let Some(geometry) = next_geometry {
            let mut ui = self.ui.get_untracked();
            if ui.geometry != geometry {
                ui.geometry = geometry;
                self.ui.set(ui);
            }
        }
    }

    pub(crate) fn pump_tick(&self, poll_desktop_events: bool) {
        self.toasts.advance();
        let current_scopes = self.scope_assignments.get_untracked();
        let plan = {
            let mut state = self.inner.borrow_mut();
            if state.controller.is_shutdown() {
                return;
            }
            let mut ui = self.ui.get_untracked();
            if let Some(win_ref) = state.window_ref.clone()
                && !state.controller.hidden
            {
                window::sync_geometry_from_window(
                    &win_ref,
                    &mut state.geometry_tracker,
                    &mut ui.geometry,
                );
            }
            ui.overlay_background = taprelay_ui::overlay_background_rgb(ui.dark);
            ui.overlay_foreground = taprelay_ui::overlay_foreground_rgb(ui.dark);

            if poll_desktop_events {
                for event in desktop::events() {
                    let action = match event {
                        DesktopEvent::Show => Action::Show,
                        DesktopEvent::Toggle => Action::Listen,
                        DesktopEvent::Quit => Action::Quit,
                        DesktopEvent::Resume => Action::Resume,
                        #[cfg(target_os = "macos")]
                        DesktopEvent::Close => Action::Close,
                        #[cfg(target_os = "macos")]
                        DesktopEvent::Settings => Action::ShowSettings,
                    };
                    if let Err(error) = state.controller.action(&mut ui, action, "") {
                        state.controller.command_error(&error);
                    }
                }
            }

            state.controller.tick(&mut ui);
            Self::build_sync_plan(&mut state, ui, &current_scopes)
        };
        self.apply_sync(plan);
    }

    pub(crate) fn begin_shutdown(&self) -> Option<ShutdownStart> {
        let mut state = self.inner.borrow_mut();
        if state.quitting {
            return None;
        }
        state.quitting = true;
        let controller = &mut state.controller;
        let fatal_error = controller
            .take_desktop_fatal_error()
            .map(|message| (message, controller.desktop.error_reporter()));
        controller.overlay.hide_with_shell(&controller.desktop);
        if matches!(
            controller.desktop,
            crate::presenter::controller::Shell::Proxy(_)
        ) {
            let mut old = std::mem::replace(
                &mut controller.desktop,
                crate::presenter::controller::Shell::headless(),
            );
            old.shutdown();
        }
        controller.shutdown();
        Some(ShutdownStart { fatal_error })
    }

    pub(crate) fn shutdown_fast(&self) {
        let mut state = self.inner.borrow_mut();
        if state.quitting {
            return;
        }
        state.quitting = true;
        state.controller.shutdown_fast();
    }

    pub fn dispatch(&self, cmd: UiCommand) {
        match cmd {
            UiCommand::SetGroupDraftName(name) => {
                let mut ui = self.ui.get_untracked();
                if ui.groups.selected_name != name {
                    ui.groups.selected_name = name;
                    self.ui.set(ui);
                }
                return;
            }
            UiCommand::SetMappingDraftName(name) => {
                let mut ui = self.ui.get_untracked();
                if ui.mapping.name != name {
                    ui.mapping.name = name;
                    self.ui.set(ui);
                }
                return;
            }
            UiCommand::ToggleSidebar => {
                let next_collapsed = !self.sidebar_collapsed.get_untracked();
                let nav_el = {
                    let mut state = self.inner.borrow_mut();
                    state.controller.runtime.config.options.sidebar_collapsed = next_collapsed;
                    state.controller.save_pending = true;
                    state.controller.save_config();
                    state.elements.get("navigation").copied()
                };
                if !untracked(reduce_motion)
                    && let Some(el) = nav_el
                {
                    el.animate_layout(LayoutTransition::new(LayoutCurve::EaseInEaseOut, 200.0));
                }
                self.sidebar_collapsed.set(next_collapsed);
                let plan = self.prepare_sync(self.ui.get_untracked());
                self.apply_sync(plan);
                return;
            }
            UiCommand::Group("browse", _) => {
                self.browse_group_app();
                return;
            }
            UiCommand::NavigateBack => {
                self.step_history(true);
                return;
            }
            UiCommand::NavigateForward => {
                self.step_history(false);
                return;
            }
            _ => {}
        }

        let mut optimistic_scope: Option<(FunctionId, BTreeSet<String>)> = None;
        let mut current_scopes = self.scope_assignments.get_untracked();
        let previous_scopes = current_scopes.clone();

        let plan = {
            let mut state = self.inner.borrow_mut();
            let mut ui = self.ui.get_untracked();
            state.controller.runtime.poll();
            if let Some(win_ref) = state.window_ref.clone()
                && !state.controller.hidden
            {
                window::sync_geometry_from_window(
                    &win_ref,
                    &mut state.geometry_tracker,
                    &mut ui.geometry,
                );
            }
            state.controller.runtime.consume_ui_input();

            let result = match &cmd {
                UiCommand::CopyDiagnostics => {
                    let report = diagnostics::connection_report(&state.controller.runtime.state);
                    let answer = set_clipboard_text(report);
                    let toasts = self.toasts;
                    let success = state.controller.tr("diagnostics.copied");
                    let failure = state.controller.tr("diagnostics.copy_failed");
                    spawn(async move {
                        match answer.await {
                            ClipboardWrite::Written => toasts.success(success),
                            ClipboardWrite::Failed => toasts.error(failure),
                            ClipboardWrite::Requested => toasts.info(success),
                        }
                    });
                    Ok(())
                }
                UiCommand::App(action, value) => state.controller.action(&mut ui, *action, value),
                UiCommand::Binding(command) => {
                    state.controller.binding_action(&mut ui, command.clone())
                }
                UiCommand::Group(command, value) => {
                    let normalized = if *command == "confirm-delete" {
                        "delete"
                    } else {
                        *command
                    };
                    state.controller.group_command(&mut ui, normalized, value)
                }
                UiCommand::Mapping(command, value) => {
                    state.controller.mapping_command(&mut ui, command, value)
                }
                UiCommand::Scope(id, groups) => {
                    let clean: BTreeSet<String> =
                        groups.iter().filter(|g| !g.is_empty()).cloned().collect();
                    let res = state
                        .controller
                        .save_function_scope(&mut ui, *id, clean.clone());
                    if res.is_ok() {
                        optimistic_scope = Some((*id, clean));
                    }
                    res
                }
                UiCommand::OpenCustomMappings => {
                    let result = state.controller.action(&mut ui, Action::Navigate, "1");
                    if result.is_ok() && ui.mode == 2 && ui.page == 1 && !ui.mapping.leave_open {
                        ui.mapping.open = true;
                        ui.mapping.error = String::new();
                    }
                    result
                }
                UiCommand::SetGroupDraftName(_)
                | UiCommand::SetMappingDraftName(_)
                | UiCommand::ToggleSidebar
                | UiCommand::NavigateBack
                | UiCommand::NavigateForward => unreachable!(),
            };

            if let Some((id, groups)) = optimistic_scope {
                if groups.is_empty() {
                    current_scopes.remove(&id);
                } else {
                    current_scopes.insert(id, groups);
                }
            }

            let had_error = result.is_err();
            if let Err(error) = result {
                match &cmd {
                    UiCommand::Group(command, _)
                        if ui.groups.confirming_delete
                            || (!ui.groups.selected_id.is_empty()
                                && *command != "request-delete") =>
                    {
                        ui.groups.form_error = error.to_string();
                    }
                    UiCommand::Group(..) | UiCommand::Scope(..) => {
                        ui.groups.error = error.to_string();
                    }
                    UiCommand::Mapping(..) => {
                        ui.mapping.error = error.to_string();
                    }
                    _ => state.controller.command_error(&error),
                }
            }

            state.controller.sync(&mut ui);
            let mut plan = Self::build_sync_plan(&mut state, ui, &current_scopes);
            if plan.scope_assignments.is_none() && current_scopes != previous_scopes {
                plan.scope_assignments = Some(current_scopes);
            }
            if had_error {
                if matches!(cmd, UiCommand::Group("rename" | "save", _))
                    && !plan.ui.groups.selected_id.is_empty()
                {
                    plan.focus_targets.push("group-name-input".to_owned());
                } else if matches!(cmd, UiCommand::Mapping("save" | "save-leave", _))
                    && plan.ui.mapping.editor
                {
                    let target = if plan.ui.mapping.conflict_slot.is_some() {
                        "mapping-conflict"
                    } else if plan.ui.mapping.inputs.is_empty() {
                        "mapping-add-input"
                    } else if plan.ui.mapping.selected_output.value.is_empty() {
                        "mapping-record-output"
                    } else {
                        "mapping-name-input"
                    };
                    plan.focus_targets.push(target.to_owned());
                }
            }
            plan
        };

        self.apply_sync(plan);
    }

    fn step_history(&self, back: bool) {
        if self.recording.get_untracked() || self.active_dialog.get_untracked() != 0 {
            return;
        }
        let ui = self.ui.get_untracked();
        if ui.mode != 2 || ui.groups.saving || ui.mapping.saving {
            return;
        }
        if back && ui.page == 1 && ui.mapping.open && ui.mapping.editor {
            self.dispatch(UiCommand::Mapping("back", String::new()));
            return;
        }
        if !back && Editor::visible(&ui).is_some() {
            return;
        }

        let current_scopes = self.scope_assignments.get_untracked();
        let plan = {
            let mut state = self.inner.borrow_mut();
            let target_index = if back {
                state.nav_index.checked_sub(1)
            } else {
                (state.nav_index + 1 < state.nav_history.len()).then_some(state.nav_index + 1)
            };
            let Some(target_index) = target_index else {
                return;
            };
            let target = state.nav_history[target_index];
            state.nav_stepping = true;
            let mut ui = self.ui.get_untracked();
            state.controller.runtime.poll();
            if let Some(win_ref) = state.window_ref.clone()
                && !state.controller.hidden
            {
                window::sync_geometry_from_window(
                    &win_ref,
                    &mut state.geometry_tracker,
                    &mut ui.geometry,
                );
            }
            state.controller.runtime.consume_ui_input();
            let result =
                state
                    .controller
                    .action(&mut ui, Action::Navigate, &target.page.to_string());
            if result.is_ok()
                && target.page == 1
                && target.mappings
                && ui.mode == 2
                && ui.page == 1
                && !ui.mapping.leave_open
            {
                ui.mapping.open = true;
                ui.mapping.error = String::new();
            }
            if let Err(error) = result {
                state.controller.command_error(&error);
            }
            state.controller.sync(&mut ui);
            if NavRoute::from_ui(&ui) == Some(target) {
                state.nav_index = target_index;
            }
            let plan = Self::build_sync_plan(&mut state, ui, &current_scopes);
            state.nav_stepping = false;
            plan
        };

        self.apply_sync(plan);
    }

    pub fn set_mapping_modifier(&self, index: usize, checked: bool) {
        let mut ui = self.ui.get_untracked();
        let field = match index {
            0 => &mut ui.mapping.ctrl,
            1 => &mut ui.mapping.shift,
            2 => &mut ui.mapping.alt,
            _ => &mut ui.mapping.meta,
        };
        if *field != checked {
            *field = checked;
            self.ui.set(ui);
        }
    }

    pub fn tr(&self, key: &str) -> String {
        self.ui.with(|ui| i18n::tr(&ui.locale, key))
    }

    pub fn tr_args(&self, key: &str, args: &[(&str, &str)]) -> String {
        let template = self.tr(key);
        replace_placeholders(&template, args)
    }

    pub fn tr_object(&self, key: &str, object: &str) -> String {
        self.ui.with(|ui| i18n::tr_object(&ui.locale, key, object))
    }

    pub fn tr_count(&self, key: &str, count: usize) -> String {
        self.ui.with(|ui| i18n::tr_count(&ui.locale, key, count))
    }

    pub fn tr_device(&self, key: &str, device: &str) -> String {
        self.tr_args(key, &[("device", device)])
    }

    #[cfg(test)]
    pub(crate) fn icon_src_build_count_for_test(&self) -> usize {
        self.inner.borrow().icon_src_builds
    }

    #[cfg(test)]
    pub(crate) fn cached_icon_count_for_test(&self) -> usize {
        self.inner.borrow().icon_sources.len()
    }

    pub fn foreground_icon(&self, path: &str) -> Option<ImageSrc> {
        let _revision = self.icon_revision.get();
        let key = taprelay_core::foreground_app::executable_identity(path);
        let mut state = self.inner.borrow_mut();
        let pixels = {
            let mut icons = state.controller.foreground_app_icons.borrow_mut();
            icons.request(path);
            icons.image(path)
        };
        let Some(pixels) = pixels else {
            state.icon_sources.remove(&key);
            return None;
        };
        if let Some((cached_pixels, cached_src)) = state.icon_sources.get(&key)
            && std::sync::Arc::ptr_eq(cached_pixels, &pixels)
        {
            return Some(cached_src.clone());
        }
        #[cfg(test)]
        {
            state.icon_src_builds += 1;
        }
        let src = taprelay_ui::raster_image_from_rgba(
            pixels.size,
            pixels.size,
            SharedIconRgba(std::sync::Arc::clone(&pixels)),
        );
        state.icon_sources.insert(key, (pixels, src.clone()));
        Some(src)
    }

    pub fn foreground_app_name(&self, path: &str, request_icon: bool) -> Option<String> {
        let _revision = self.icon_revision.get();
        let state = self.inner.borrow();
        let mut icons = state.controller.foreground_app_icons.borrow_mut();
        if request_icon {
            icons.request(path);
        } else {
            icons.request_name(path);
        }
        icons.name(path).map(str::to_owned)
    }

    pub fn foreground_app_path(&self, id: &str) -> String {
        let _revision = self.icon_revision.get();
        let state = self.inner.borrow();
        let icons = state.controller.foreground_app_icons.borrow();
        icons.display_path(id).to_owned()
    }

    pub fn foreground_app_missing(&self, path: &str) -> bool {
        let _revision = self.icon_revision.get();
        let state = self.inner.borrow();
        let icons = state.controller.foreground_app_icons.borrow();
        icons.missing(path)
    }

    pub fn register_element(&self, id: impl Into<String>, el: ElementRef) {
        self.inner.borrow_mut().elements.insert(id.into(), el);
    }

    pub fn focus_element(&self, id: &str) {
        if self.active_dialog.get_untracked() != 0 {
            let mut state = self.inner.borrow_mut();
            if state.pending_focus.as_deref() == Some(id) {
                state.pending_focus = None;
            }
            return;
        }
        let found = {
            let mut state = self.inner.borrow_mut();
            let el = state.elements.get(id).copied();
            if el.is_some_and(|e| e.node().is_some()) {
                if state.pending_focus.as_deref() == Some(id) {
                    state.pending_focus = None;
                }
                el
            } else {
                state.pending_focus = Some(id.to_owned());
                None
            }
        };
        if let Some(el) = found {
            el.focus();
            return;
        }
        let this = self.clone();
        let target = id.to_owned();
        after_answer(move || {
            let deferred = {
                let mut state = this.inner.borrow_mut();
                if this.active_dialog.get_untracked() != 0 {
                    if state.pending_focus.as_deref() == Some(target.as_str()) {
                        state.pending_focus = None;
                    }
                    return;
                }
                if state.pending_focus.as_deref() != Some(target.as_str()) {
                    return;
                }
                let el = state.elements.get(&target).copied();
                if el.is_some_and(|e| e.node().is_some()) {
                    state.pending_focus = None;
                    el
                } else {
                    None
                }
            };
            if let Some(el) = deferred {
                el.focus();
            }
        });
    }

    pub fn take_pending_focus(&self, id: &str) -> bool {
        let mut state = self.inner.borrow_mut();
        if state.pending_focus.as_deref() == Some(id) {
            state.pending_focus = None;
            true
        } else {
            false
        }
    }

    pub fn set_cancel_button_layout(&self, rect_in_window: Option<(f32, f32, f32, f32)>) {
        let mut state = self.inner.borrow_mut();
        if !state.controller.recording() {
            state.cancel_rect_in_window = None;
            state.controller.set_capture_cancel_rect(None);
            return;
        }
        state.cancel_rect_in_window = rect_in_window;
        let rect = rect_in_window.map(|(x, y, w, h)| {
            CaptureCancelRect::for_window_client_points(
                state.window_content_origin,
                x,
                y,
                w,
                h,
                state.window_scale_factor,
            )
        });
        state.controller.set_capture_cancel_rect(rect);
    }

    pub fn handle_capture_key(&self, key: &str, down: bool) {
        let normalized = normalize_key_name(key);
        let cancel = {
            let mut state = self.inner.borrow_mut();
            if !state.controller.recording() || !state.controller.desktop.is_headless() {
                return;
            }
            if normalized == "escape" && down {
                true
            } else {
                if let Some(code) = crate::platform::capture_key::virtual_key(&normalized) {
                    state.controller.runtime.window_key(InputEvent {
                        code: InputCode::Key(code),
                        down,
                        captured: Instant::now(),
                    });
                }
                false
            }
        };
        if cancel {
            self.dispatch(UiCommand::Binding(BindingCommand::CancelCapture));
        }
    }

    fn browse_group_app(&self) {
        let (snap_id, editor_request, prompt) = {
            let mut state = self.inner.borrow_mut();
            let ui = self.ui.get_untracked();
            if ui.groups.selected_id.is_empty() || ui.groups.busy || state.controller.recording() {
                return;
            }
            state.controller.runtime.poll();
            state.controller.runtime.consume_ui_input();
            (
                ui.groups.selected_id.clone(),
                ui.groups.focus_request,
                state.controller.tr("groups.browse"),
            )
        };
        let this = self.clone();
        spawn(async move {
            let result = file_dialog()
                .title(prompt.clone())
                .button_label(prompt)
                .open_file()
                .await;
            let current = this.ui.get_untracked();
            if current.groups.selected_id != snap_id
                || current.groups.focus_request != editor_request
            {
                return;
            }
            match result {
                Ok(Some(path)) => {
                    this.dispatch(UiCommand::Group(
                        "picked",
                        path.to_string_lossy().into_owned(),
                    ));
                }
                Ok(None) => {}
                Err(error) => {
                    let mut next = this.ui.get_untracked();
                    next.groups.form_error = error;
                    this.ui.set(next);
                }
            }
        });
    }

    fn prepare_sync(&self, ui: Presentation) -> SyncPlan {
        let current_scopes = self.scope_assignments.get_untracked();
        let mut state = self.inner.borrow_mut();
        Self::build_sync_plan(&mut state, ui, &current_scopes)
    }

    fn build_sync_plan(
        state: &mut UiState,
        mut ui: Presentation,
        current_scopes: &BTreeMap<FunctionId, BTreeSet<String>>,
    ) -> SyncPlan {
        ui.overlay_background = taprelay_ui::overlay_background_rgb(ui.dark);
        ui.overlay_foreground = taprelay_ui::overlay_foreground_rgb(ui.dark);

        let dark_change = if state.last_dark != Some(ui.dark) {
            state.last_dark = Some(ui.dark);
            Some(ui.dark)
        } else {
            None
        };

        let next_dialog = dialogs::compute_active_dialog(&ui, &state.controller);
        let release_notes_visible = next_dialog == 3 && !ui.update_status.committing();
        if release_notes_visible && !state.last_release_dialog_notes_visible {
            let _ = state
                .controller
                .action(&mut ui, Action::LoadUpdateNotes, "");
        }
        state.last_release_dialog_notes_visible = release_notes_visible;

        let feedback_toast = state.controller.take_feedback();
        let progress_change = if state.last_progress_message != ui.progress_message {
            state.last_progress_message = ui.progress_message.clone();
            Some(ui.progress_message.clone())
        } else {
            None
        };

        let mut saving_scopes = BTreeSet::new();
        let mut next_scopes = current_scopes.clone();
        let rules = &state.controller.runtime.config.foreground_app_rules;
        for def in function::FUNCTION_CATALOG {
            if state.controller.runtime.saving_function_scope(def.id) {
                saving_scopes.insert(def.id);
            } else if !ui.groups.busy || !state.scopes_seeded {
                match rules.assignments.get(&def.id) {
                    Some(groups) if !groups.is_empty() => {
                        next_scopes.insert(def.id, groups.clone());
                    }
                    _ => {
                        next_scopes.remove(&def.id);
                    }
                }
            }
        }
        state.scopes_seeded = true;
        let scope_assignments = (&next_scopes != current_scopes).then_some(next_scopes);

        let mut focus_targets = Vec::new();
        if ui.groups.focus_request != state.group_focus_request {
            state.group_focus_request = ui.groups.focus_request;
            if !ui.groups.selected_id.is_empty() {
                focus_targets.push("group-name-input".to_owned());
            }
        }
        if ui.mapping.focus_request != state.mapping_focus_request {
            state.mapping_focus_request = ui.mapping.focus_request;
            if ui.mapping.editor
                && let Some(draft) = &state.controller.mapping_draft
            {
                let trigger = if ui.mapping.new_mapping {
                    "mapping-create".to_owned()
                } else {
                    format!("mapping-edit-{}", draft.mapping.id)
                };
                state.mapping_editor_focus = Some(EditorFocus::new(trigger));
                let target = if ui.mapping.inputs.is_empty() {
                    "mapping-add-input"
                } else {
                    "mapping-input-0"
                };
                focus_targets.push(target.to_owned());
            }
        }
        if let Some(focus) = &mut state.mapping_editor_focus
            && let Some(trigger) = focus.take_restore(
                ui.mapping.editor,
                ui.mode == 2 && ui.page == 1 && ui.mapping.open,
            )
        {
            focus_targets.push(trigger);
        }

        let window_command = ui.window_command.take();

        let ripple_visible = !state.controller.hidden
            && state.window_visible
            && !untracked(reduce_motion)
            && ui.mode == 2
            && ui.page == 0;
        let (ripple_pulses, clear_ripples) = if !ripple_visible {
            let had_previous = state.last_input_count.take().is_some();
            (0, had_previous)
        } else {
            let prev = state.last_input_count.replace(ui.input_count);
            let pulses = match prev {
                Some(prev) if ui.input_count > prev => {
                    (ui.input_count - prev).min(taprelay_ui::MAX_RIPPLE_RINGS as u64)
                }
                _ => 0,
            };
            (pulses, false)
        };

        let icon_revision = if ui.groups.icon_revision != state.last_icon_revision {
            state.last_icon_revision = ui.groups.icon_revision;
            let icons = state.controller.foreground_app_icons.borrow();
            state.icon_sources.retain(|key, (cached_pixels, _)| {
                icons
                    .image_by_identity(key)
                    .is_some_and(|current| std::sync::Arc::ptr_eq(&current, cached_pixels))
            });
            Some(ui.groups.icon_revision)
        } else {
            None
        };

        let recording = state.controller.recording();
        if !recording {
            state.cancel_rect_in_window = None;
        }

        if !state.nav_stepping
            && let Some(current) = NavRoute::from_ui(&ui)
        {
            if state.nav_history.is_empty() {
                state.nav_history.push(current);
                state.nav_index = 0;
            } else if state.nav_history[state.nav_index] != current {
                state.nav_history.truncate(state.nav_index + 1);
                state.nav_history.push(current);
                state.nav_index = state.nav_history.len() - 1;
                if state.nav_history.len() > MAX_NAV_HISTORY {
                    state.nav_history.remove(0);
                    state.nav_index = state.nav_index.saturating_sub(1);
                }
            }
        }

        SyncPlan {
            ui,
            recording,
            saving_scopes,
            scope_assignments,
            icon_revision,
            mica_active: state.controller.mica_active(),
            active_dialog: next_dialog,
            dark_change,
            feedback_toast,
            progress_change,
            ripple_pulses,
            clear_ripples,
            focus_targets,
            window_command,
            window_ref: state.window_ref.clone(),
        }
    }

    fn apply_sync(&self, plan: SyncPlan) {
        if let Some(is_dark) = plan.dark_change {
            set_color_scheme(if is_dark {
                Appearance::Dark
            } else {
                Appearance::Light
            });
        }

        let ui = plan.ui;
        let recording = plan.recording;
        let saving_scopes = plan.saving_scopes;
        let scope_assignments = plan.scope_assignments;
        let icon_revision = plan.icon_revision;
        let mica_active = plan.mica_active;
        let active_dialog = plan.active_dialog;

        batch(|| {
            self.ui.set(ui);
            self.recording.set(recording);
            self.saving_scopes.set(saving_scopes);
            if let Some(scopes) = scope_assignments {
                self.scope_assignments.set(scopes);
            }
            if let Some(revision) = icon_revision {
                self.icon_revision.set(revision);
            }
            self.mica_active.set(mica_active);
            self.active_dialog.set(active_dialog);
        });

        if let Some((kind, message)) = plan.feedback_toast {
            toasts::push_feedback(self.toasts, kind, message);
        }
        if let Some(progress) = plan.progress_change {
            toasts::set_progress(self.toasts, progress);
        }

        if plan.clear_ripples {
            self.ripples.clear();
        } else {
            for _ in 0..plan.ripple_pulses {
                self.ripples.pulse();
            }
        }

        for target in plan.focus_targets {
            self.focus_element(&target);
        }

        if let Some(command) = plan.window_command {
            window::execute_window_command(self, plan.window_ref.as_ref(), command);
        }
    }
}

fn replace_placeholders(template: &str, args: &[(&str, &str)]) -> String {
    if args.is_empty() || !template.contains("%{") {
        return template.to_owned();
    }
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("%{") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        if let Some(end) = after_open.find('}') {
            let key = &after_open[..end];
            if let Some((_, value)) = args.iter().find(|(k, _)| *k == key) {
                out.push_str(value);
            } else {
                out.push_str(&rest[start..start + 2 + end + 1]);
            }
            rest = &after_open[end + 1..];
        } else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn normalize_key_name(key: &str) -> String {
    match key {
        " " | "Spacebar" => "space".to_owned(),
        "ArrowLeft" => "left".to_owned(),
        "ArrowRight" => "right".to_owned(),
        "ArrowUp" => "up".to_owned(),
        "ArrowDown" => "down".to_owned(),
        other => other.to_ascii_lowercase(),
    }
}
