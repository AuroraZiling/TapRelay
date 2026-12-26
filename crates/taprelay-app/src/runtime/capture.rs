use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaptureCancelRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl CaptureCancelRect {
    pub fn contains(self, x: i32, y: i32) -> bool {
        self.left < self.right
            && self.top < self.bottom
            && x >= self.left
            && x < self.right
            && y >= self.top
            && y < self.bottom
    }

    pub fn from_hook_origin_and_points(
        origin_x: i32,
        origin_y: i32,
        local_left: f32,
        local_top: f32,
        width: f32,
        height: f32,
        points_to_hook_scale: f32,
    ) -> Self {
        let scale = if points_to_hook_scale.is_finite() && points_to_hook_scale > 0.0 {
            points_to_hook_scale
        } else {
            1.0
        };
        let w = width.max(0.0);
        let h = height.max(0.0);
        Self {
            left: origin_x.saturating_add((local_left * scale).round() as i32),
            top: origin_y.saturating_add((local_top * scale).round() as i32),
            right: origin_x.saturating_add(((local_left + w) * scale).round() as i32),
            bottom: origin_y.saturating_add(((local_top + h) * scale).round() as i32),
        }
    }

    pub fn from_quartz_points(
        content_left: f32,
        content_top: f32,
        local_left: f32,
        local_top: f32,
        width: f32,
        height: f32,
    ) -> Self {
        let left = content_left + local_left;
        let top = content_top + local_top;
        Self {
            left: left.round() as i32,
            top: top.round() as i32,
            right: (left + width.max(0.0)).round() as i32,
            bottom: (top + height.max(0.0)).round() as i32,
        }
    }

    pub fn for_window_client_points(
        content_origin_points: (f32, f32),
        local_left: f32,
        local_top: f32,
        width: f32,
        height: f32,
        window_scale_factor: f32,
    ) -> Self {
        #[cfg(target_os = "macos")]
        {
            let _ = window_scale_factor;
            Self::from_quartz_points(
                content_origin_points.0,
                content_origin_points.1,
                local_left,
                local_top,
                width,
                height,
            )
        }
        #[cfg(windows)]
        {
            if let Some(((origin_x, origin_y), dpi_scale)) =
                crate::platform::desktop::window_client_origin_and_scale()
            {
                return Self::from_hook_origin_and_points(
                    origin_x, origin_y, local_left, local_top, width, height, dpi_scale,
                );
            }
            let scale = if window_scale_factor.is_finite() && window_scale_factor > 0.0 {
                window_scale_factor
            } else {
                1.0
            };
            Self::from_hook_origin_and_points(
                (content_origin_points.0 * scale).round() as i32,
                (content_origin_points.1 * scale).round() as i32,
                local_left,
                local_top,
                width,
                height,
                scale,
            )
        }
    }

    pub(crate) fn as_tuple(self) -> (i32, i32, i32, i32) {
        (self.left, self.top, self.right, self.bottom)
    }

    pub(crate) fn from_tuple((left, top, right, bottom): (i32, i32, i32, i32)) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapturePhase {
    WaitingForRelease,
    Recording,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureError {
    Invalid,
    Duplicate(FunctionId),
    DuplicateMapping(String),
    Commit(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureKind {
    Function(CaptureTarget),
    MappingInput {
        slot: usize,
        draft: taprelay_core::mapping::CustomMapping,
    },
    MappingOutput,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureSession {
    pub kind: CaptureKind,
    pub phase: CapturePhase,
    pub preview: Vec<InputCode>,
    pub error: Option<CaptureError>,
}

impl Runtime {
    pub(super) fn record(&mut self, kind: CaptureKind) -> Result<()> {
        self.ensure_input()?;
        self.capture = Some(CaptureSession {
            kind,
            phase: CapturePhase::WaitingForRelease,
            preview: Vec::new(),
            error: None,
        });
        self.configure_input();
        self.epoch = Instant::now();
        self.recorder.reset();
        self.capture_state = InputState::default();
        self.cancel_pointer_active = false;
        self.window_keys.clear();
        Ok(())
    }

    pub fn apply_binding_command(&mut self, command: BindingCommand) -> Result<()> {
        self.consume_ui_input();
        match command {
            BindingCommand::BeginCustomCapture {
                output,
                slot,
                draft,
            } => {
                anyhow::ensure!(
                    output || (slot <= draft.shortcuts.len() && slot < 2),
                    "Shortcut slot unavailable"
                );
                self.finish_recording();
                self.record(if output {
                    CaptureKind::MappingOutput
                } else {
                    CaptureKind::MappingInput { slot, draft }
                })
            }
            BindingCommand::BeginFirstPlayPause => {
                let id = FunctionId::MediaPlayPause;
                anyhow::ensure!(
                    self.functions[&id].shortcuts.is_empty(),
                    "Play/Pause already has a shortcut"
                );
                self.finish_recording();
                self.record(CaptureKind::Function(CaptureTarget { id, slot: 0 }))
            }
            BindingCommand::BeginCapture(target) => {
                let config = self
                    .functions
                    .get(&target.id)
                    .context("Function no longer exists")?;
                anyhow::ensure!(config.enabled, "Function is disabled");
                anyhow::ensure!(
                    target.slot <= config.shortcuts.len() && target.slot < 2,
                    "Shortcut slot unavailable"
                );
                self.finish_recording();
                self.record(CaptureKind::Function(target))
            }
            BindingCommand::CancelCapture => {
                self.finish_recording();
                Ok(())
            }
            BindingCommand::DeleteShortcut(target) => {
                self.finish_recording();
                self.remove_shortcut(target.id, target.slot)
            }
            BindingCommand::SetFunctionEnabled { id, enabled } => {
                self.finish_recording();
                self.set_function_enabled(id, enabled)
            }
        }
    }

    pub(super) fn finish_recording(&mut self) {
        if !self.recording() {
            return;
        }
        self.capture = None;
        *self.cancel_rect.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.cancel_pointer_active = false;
        self.configure_input();
        self.window_keys.clear();
        self.epoch = Instant::now();
        self.capture_state = InputState::default();
        self.recorder.reset();
        self.discard_events();
        if !self.input_required() {
            self.input.take();
        }
    }

    pub fn recording(&self) -> bool {
        self.capture.is_some()
    }

    pub fn capture(&self) -> Option<&CaptureSession> {
        self.capture.as_ref()
    }

    pub(super) fn capture_waiting(&self) -> bool {
        self.capture
            .as_ref()
            .is_some_and(|capture| capture.phase == CapturePhase::WaitingForRelease)
    }

    pub(super) fn custom_capture_error(&self, shortcut: &Shortcut) -> Option<CaptureError> {
        use taprelay_core::mapping::{self, MappingOutput, RuleId};
        let capture = self.capture.as_ref()?;
        if capture.kind == CaptureKind::MappingOutput {
            return MappingOutput::from_shortcut(shortcut)
                .is_none()
                .then_some(CaptureError::Invalid);
        }
        let CaptureKind::MappingInput { slot, draft } = &capture.kind else {
            return None;
        };
        if !shortcut.valid() {
            return Some(CaptureError::Invalid);
        }
        mapping::shortcut_conflict(
            &self.functions,
            &self.foreground_app_rules,
            &self.custom_mappings,
            draft,
            *slot,
            shortcut,
        )
        .map(|rule| match rule {
            RuleId::Function(id) => CaptureError::Duplicate(id),
            RuleId::Mapping(id) => CaptureError::DuplicateMapping(if id == draft.id {
                draft.name.clone()
            } else {
                self.custom_mappings
                    .iter()
                    .find(|mapping| mapping.id == id)
                    .map_or_else(String::new, |mapping| mapping.name.clone())
            }),
        })
    }

    pub(super) fn submit_capture(&mut self, shortcut: Shortcut) {
        let Some(capture) = &self.capture else { return };
        let (function, output, slot) = match capture.kind {
            CaptureKind::Function(target) => (Some(target.id), false, target.slot),
            CaptureKind::MappingInput { slot, .. } => (None, false, slot),
            CaptureKind::MappingOutput => (None, true, 2),
        };
        let Some(id) = function else {
            if let Some(error) = self.custom_capture_error(&shortcut) {
                self.capture.as_mut().unwrap().error = Some(error);
                return;
            }
            self.next_capture_result += 1;
            self.custom_capture_result = Some((self.next_capture_result, output, slot, shortcut));
            self.finish_recording();
            return;
        };
        let error = if !shortcut.valid() {
            Some(CaptureError::Invalid)
        } else if let Some(conflict) = self.functions.iter().find_map(|(&other, config)| {
            config
                .shortcuts
                .iter()
                .enumerate()
                .any(|(other_slot, candidate)| {
                    (other, other_slot) != (id, slot)
                        && candidate == &shortcut
                        && self.foreground_app_rules.overlaps(id, other)
                })
                .then_some(other)
        }) {
            Some(CaptureError::Duplicate(conflict))
        } else if let Some(mapping) = self.custom_mappings.iter().find(|mapping| {
            mapping.shortcuts.contains(&shortcut)
                && taprelay_core::mapping::scopes_overlap(
                    &self.foreground_app_rules,
                    &self
                        .foreground_app_rules
                        .assignments
                        .get(&id)
                        .cloned()
                        .unwrap_or_default(),
                    &mapping.groups,
                )
        }) {
            Some(CaptureError::DuplicateMapping(mapping.name.clone()))
        } else {
            self.replace_shortcut(id, slot, shortcut)
                .err()
                .map(|error| CaptureError::Commit(error.to_string()))
        };
        if let Some(error) = error {
            self.capture.as_mut().unwrap().error = Some(error);
        } else {
            tracing::info!(function_id = id.stable_id(), slot, "Binding shortcut saved");
            self.finish_recording();
        }
    }
}
