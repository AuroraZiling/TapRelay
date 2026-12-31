use super::*;
use crate::{
    platform,
    presenter::presentation::{MappingInput, MappingOutputOption, MappingRow, input},
};
use std::collections::BTreeSet;
use taprelay_core::{
    function::ModifierSet,
    input::{InputCode, MouseButton},
    mapping::{self, CustomMapping, MappingOutput, RuleId},
};

pub struct MappingDraft {
    pub mapping: CustomMapping,
    original: CustomMapping,
    new: bool,
}
pub(super) enum MappingSave {
    Editor,
    Change,
}

impl Controller {
    fn mapping_pull(&mut self, ui: &mut Presentation) {
        let Some(draft) = &mut self.mapping_draft else {
            return;
        };
        draft.mapping.name = ui.mapping.name.clone().to_string();
        draft.mapping.output = with_ui_modifiers(
            output_from_choice(&ui.mapping.selected_output.clone().value).unwrap_or(
                MappingOutput::Keyboard {
                    usage: 0,
                    modifiers: 0,
                },
            ),
            ui,
        );
    }

    pub fn mapping_dirty(&mut self, ui: &mut Presentation) -> bool {
        self.sync_mapping_capture(ui);
        self.mapping_pull(ui);
        self.mapping_draft
            .as_ref()
            .is_some_and(|draft| draft.mapping != draft.original)
    }

    pub fn mapping_leave(
        &mut self,
        ui: &mut Presentation,
        next: Option<(Action, String)>,
    ) -> Result<bool> {
        if self.pending_mappings.is_some() {
            return Ok(false);
        }
        self.cancel_capture()?;
        if self.mapping_dirty(ui) {
            self.pending_navigation = next;
            ui.mapping.leave_open = true;
            if self.hidden {
                self.show_window(ui)?;
            }
            return Ok(false);
        }
        self.mapping_close_editor(ui);
        Ok(true)
    }

    fn mapping_close_editor(&mut self, ui: &mut Presentation) {
        self.mapping_draft = None;
        ui.mapping.editor = false;
        ui.mapping.saving = false;
        ui.mapping.error = "".into();
        ui.mapping.conflict_slot = None;
        ui.mapping.input_error.clear();
        ui.mapping.leave_open = false;
    }

    fn mapping_finish_leave(&mut self, ui: &mut Presentation) -> Result<()> {
        self.mapping_close_editor(ui);
        self.continue_navigation(ui)
    }

    pub fn mapping_command(
        &mut self,
        ui: &mut Presentation,
        command: &str,
        value: &str,
    ) -> Result<()> {
        match command {
            "cancel-capture" => {
                self.cancel_capture()?;
                return Ok(());
            }
            "stay" => {
                ui.mapping.leave_open = false;
                self.pending_navigation = None;
                return Ok(());
            }
            "discard" => {
                return self.mapping_finish_leave(ui);
            }
            "back" => {
                if ui.mapping.editor {
                    self.mapping_leave(ui, None)?;
                } else {
                    ui.mapping.open = false;
                    ui.mapping.error = "".into();
                }
                return Ok(());
            }
            _ => {}
        }
        anyhow::ensure!(!self.editor_locked(), self.tr(keys::RUNTIME_BUSY));
        self.sync_mapping_capture(ui);
        self.mapping_pull(ui);
        ui.mapping.error = "".into();
        match command {
            "open" => {
                ui.mapping.open = true;
            }
            "create" | "edit" => {
                let new = command != "edit";
                let id = new_mapping_id(&self.runtime.config.custom_mappings);
                let rule = if command == "edit" {
                    self.runtime
                        .config
                        .custom_mappings
                        .iter()
                        .find(|rule| rule.id.to_string() == value)
                        .context("Mapping no longer exists")?
                        .clone()
                } else {
                    CustomMapping {
                        id,
                        name: String::new(),
                        enabled: true,
                        shortcuts: Vec::new(),
                        output: MappingOutput::Keyboard {
                            usage: 0,
                            modifiers: 0,
                        },
                        groups: Default::default(),
                    }
                };
                self.mapping_draft = Some(MappingDraft {
                    original: rule.clone(),
                    mapping: rule,
                    new,
                });
                self.last_mapping_capture = self
                    .runtime
                    .custom_capture_result
                    .as_ref()
                    .map_or(0, |result| result.0);
                ui.mapping.open = true;
                ui.mapping.editor = true;
                ui.mapping.new_mapping = new;
                self.sync_output_options(ui);
                ui.mapping.focus_request += 1;
                ui.mapping.name = self.mapping_draft.as_ref().unwrap().mapping.name.clone();
                ui.mapping.ctrl = false;
                ui.mapping.shift = false;
                ui.mapping.alt = false;
                ui.mapping.meta = false;
                self.mapping_output_to_ui(ui);
                self.sync_mapping_draft(ui);
            }
            "select-output" => {
                let output = with_ui_modifiers(
                    output_from_choice(value).context("Unsupported receiver key")?,
                    ui,
                );
                self.mapping_draft
                    .as_mut()
                    .context("Missing mapping draft")?
                    .mapping
                    .output = output;
                self.mapping_output_to_ui(ui);
            }
            "capture-input" | "capture-output" => {
                self.runtime
                    .apply_binding_command(BindingCommand::BeginCustomCapture {
                        output: command == "capture-output",
                        slot: if command == "capture-output" {
                            2
                        } else {
                            value.parse()?
                        },
                        draft: self
                            .mapping_draft
                            .as_ref()
                            .context("Missing mapping draft")?
                            .mapping
                            .clone(),
                    })?;
            }
            "remove-input" => {
                let index: usize = value.parse()?;
                let draft = self
                    .mapping_draft
                    .as_mut()
                    .context("Missing mapping draft")?;
                anyhow::ensure!(index < draft.mapping.shortcuts.len(), "Invalid input slot");
                draft.mapping.shortcuts.remove(index);
                self.sync_mapping_draft(ui);
            }
            "scope" => {
                let draft = self
                    .mapping_draft
                    .as_mut()
                    .context("Missing mapping draft")?;
                if value.is_empty() {
                    draft.mapping.groups.clear();
                } else if !draft.mapping.groups.remove(value) {
                    draft.mapping.groups.insert(value.to_owned());
                }
                self.sync_mapping_draft(ui);
            }
            "save" | "save-leave" => {
                let draft = self
                    .mapping_draft
                    .as_ref()
                    .context("Missing mapping draft")?;
                let mut mapping = draft.mapping.clone();
                mapping.name = mapping.name.trim().to_owned();
                if mapping.name.is_empty()
                    && let Some(input) = mapping.shortcuts.first()
                    && mapping.output.valid()
                {
                    let base = format!(
                        "{} → {}",
                        input::shortcut_labels(self.locale(), input).join("+"),
                        self.mapping_output_label(mapping.output)
                    );
                    mapping.name = unique_mapping_name(&base, &self.runtime.config.custom_mappings);
                }
                let mut candidate = self.runtime.config.custom_mappings.clone();
                if draft.new {
                    candidate.push(mapping);
                } else {
                    *candidate
                        .iter_mut()
                        .find(|rule| rule.id == draft.mapping.id)
                        .context("Mapping no longer exists")? = mapping;
                }
                if let Err(error) = self.validate_mappings(&candidate) {
                    if command == "save-leave" {
                        ui.mapping.leave_open = false;
                        self.pending_navigation = None;
                    }
                    return Err(error);
                }
                self.runtime
                    .set_custom_mappings(candidate.clone(), &self.path)?;
                self.pending_mappings = Some((candidate, MappingSave::Editor));
                ui.mapping.leave_open = false;
                ui.mapping.saving = true;
            }
            "toggle" | "delete" => {
                let mut candidate = self.runtime.config.custom_mappings.clone();
                let index = candidate
                    .iter()
                    .position(|rule| rule.id.to_string() == value)
                    .context("Mapping no longer exists")?;
                if command == "toggle" {
                    candidate[index].enabled = !candidate[index].enabled;
                } else {
                    candidate.remove(index);
                };
                self.runtime
                    .set_custom_mappings(candidate.clone(), &self.path)?;
                self.pending_mappings = Some((candidate, MappingSave::Change));
            }
            _ => bail!("Unknown mapping command"),
        }
        Ok(())
    }

    fn validate_mappings(&self, candidate: &[CustomMapping]) -> Result<()> {
        if let Some((_, message)) = self.mapping_conflict() {
            bail!(message);
        }
        if let Some(draft) = &self.mapping_draft {
            anyhow::ensure!(
                !draft.mapping.shortcuts.is_empty(),
                self.tr(keys::MAPPINGS_MISSING_INPUT)
            );
            anyhow::ensure!(
                draft.mapping.output.valid(),
                self.tr(keys::MAPPINGS_MISSING_OUTPUT)
            );
        }
        anyhow::ensure!(
            mapping::valid(
                &self.runtime.config.functions,
                &self.runtime.config.foreground_app_rules,
                candidate
            ),
            self.tr(keys::MAPPINGS_INVALID)
        );
        Ok(())
    }

    fn mapping_output_to_ui(&self, ui: &mut Presentation) {
        let Some(draft) = &self.mapping_draft else {
            return;
        };
        ui.mapping.selected_output = output_option(self.locale(), draft.mapping.output);
        if let MappingOutput::Keyboard { modifiers, .. } = draft.mapping.output {
            ui.mapping.ctrl = modifiers & 1 != 0;
            ui.mapping.shift = modifiers & 2 != 0;
            ui.mapping.alt = modifiers & 4 != 0;
            ui.mapping.meta = modifiers & 8 != 0;
        }
    }

    fn sync_mapping_draft(&self, ui: &mut Presentation) {
        let Some(draft) = &self.mapping_draft else {
            return;
        };
        ui.mapping.inputs = draft
            .mapping
            .shortcuts
            .iter()
            .map(|shortcut| MappingInput {
                keys: input::shortcut_labels(self.locale(), shortcut),
                primary: shortcut.primary_code(),
            })
            .collect();
        let mut scopes = vec![crate::presenter::presentation::ForegroundAppScopeOption {
            id: "".into(),
            name: self.tr(keys::COMMON_ALL_APPS),
            checked: draft.mapping.groups.is_empty(),
        }];
        scopes.extend(
            self.runtime
                .config
                .foreground_app_rules
                .groups
                .iter()
                .map(
                    |(id, group)| crate::presenter::presentation::ForegroundAppScopeOption {
                        id: id.clone(),
                        name: group.name.clone(),
                        checked: draft.mapping.groups.contains(id),
                    },
                ),
        );
        ui.mapping.scopes = scopes;
        ui.mapping.scope_label = self.mapping_scope_label(Some(&draft.mapping.groups));
    }

    fn mapping_scope_label(&self, groups: Option<&BTreeSet<String>>) -> String {
        let Some(groups) = groups.filter(|groups| !groups.is_empty()) else {
            return self.tr(keys::COMMON_ALL_APPS);
        };
        groups
            .iter()
            .filter_map(|id| self.runtime.config.foreground_app_rules.groups.get(id))
            .map(|group| group.name.as_str())
            .collect::<Vec<_>>()
            .join(" / ")
    }

    fn sync_mapping_capture(&mut self, ui: &mut Presentation) {
        if let Some((serial, output, slot, shortcut)) = self.runtime.custom_capture_result.clone()
            && serial != self.last_mapping_capture
        {
            self.last_mapping_capture = serial;
            self.mapping_pull(ui);
            if let Some(draft) = &mut self.mapping_draft {
                if output {
                    if let Some(output) = MappingOutput::from_shortcut(&shortcut) {
                        draft.mapping.output = with_ui_modifiers(output, ui);
                    }
                    self.mapping_output_to_ui(ui);
                } else if slot < 2 {
                    if slot == draft.mapping.shortcuts.len() {
                        draft.mapping.shortcuts.push(shortcut);
                    } else if let Some(input) = draft.mapping.shortcuts.get_mut(slot) {
                        *input = shortcut;
                    }
                }
                self.sync_mapping_draft(ui);
            }
        }
    }

    pub fn sync_mapping_operation(&mut self, ui: &mut Presentation) {
        if !self.runtime.busy()
            && let Some((candidate, purpose)) = self.pending_mappings.take()
        {
            if self.runtime.take_custom_mappings_saved() == Some(true)
                && self.runtime.config.custom_mappings == candidate
            {
                match purpose {
                    MappingSave::Editor => {
                        if let Err(error) = self.mapping_finish_leave(ui) {
                            ui.mapping.error = error.to_string();
                        }
                    }
                    MappingSave::Change => {}
                }
            } else {
                ui.mapping.saving = false;
                ui.mapping.error = self.tr(keys::COMMON_SAVE_FAILED);
                self.pending_navigation = None;
            }
        }
        self.sync_mapping_capture(ui);
        ui.mapping.busy = self.editor_locked();
        let capture = self
            .runtime
            .capture()
            .filter(|capture| !matches!(capture.kind, CaptureKind::Function(_)));
        ui.mapping.capture_slot = capture.map_or(-1, |capture| match capture.kind {
            CaptureKind::MappingInput { slot, .. } => slot as i32,
            CaptureKind::MappingOutput => 2,
            CaptureKind::Function(_) => -1,
        });
        ui.mapping.capture_text = capture
            .map(|capture| {
                if capture.phase == CapturePhase::WaitingForRelease {
                    self.tr(keys::CAPTURE_RELEASE)
                } else if capture.preview.is_empty() {
                    self.tr(keys::CAPTURE_RECORDING)
                } else {
                    input::capture_preview(self.locale(), capture)
                }
            })
            .unwrap_or_default();
        ui.mapping.capture_error = capture
            .and_then(|capture| capture.error.as_ref())
            .map(|error| self.mapping_capture_error(error))
            .unwrap_or_default();
        let conflict = self.mapping_conflict();
        ui.mapping.conflict_slot = conflict.as_ref().map(|(slot, _)| *slot);
        ui.mapping.input_error = conflict.map(|(_, message)| message).unwrap_or_default();
    }

    fn mapping_conflict(&self) -> Option<(usize, String)> {
        let draft = &self.mapping_draft.as_ref()?.mapping;
        let config = &self.runtime.config;
        draft
            .shortcuts
            .iter()
            .enumerate()
            .find_map(|(slot, shortcut)| {
                let rule = mapping::shortcut_conflict(
                    &config.functions,
                    &config.foreground_app_rules,
                    &config.custom_mappings,
                    draft,
                    slot,
                    shortcut,
                )?;
                let (owner, scope) = self.conflict_owner(rule);
                let shortcut = input::shortcut_labels(self.locale(), shortcut).join("+");
                let message = rust_i18n::t!(
                    keys::MAPPINGS_CONFLICT,
                    locale = self.locale(),
                    shortcut = shortcut,
                    owner = owner,
                    scope = scope
                )
                .into_owned();
                Some((slot, message))
            })
    }

    fn conflict_owner(&self, rule: RuleId) -> (String, String) {
        let config = &self.runtime.config;
        let (name, groups) = match rule {
            RuleId::Function(id) => (
                self.tr(function::function_definition(id).name_key),
                config.foreground_app_rules.assignments.get(&id),
            ),
            RuleId::Mapping(id) => {
                if let Some(draft) = &self.mapping_draft
                    && draft.mapping.id == id
                {
                    (
                        self.tr(keys::MAPPINGS_THIS_MAPPING),
                        Some(&draft.mapping.groups),
                    )
                } else {
                    let mapping = config
                        .custom_mappings
                        .iter()
                        .find(|m| m.id == id)
                        .expect("conflicting rule came from custom_mappings");
                    (mapping.name.clone(), Some(&mapping.groups))
                }
            }
        };
        (name, self.mapping_scope_label(groups))
    }

    pub(super) fn mapping_capture_error(&self, error: &CaptureError) -> String {
        let rule = match error {
            CaptureError::Invalid => return self.tr(keys::CAPTURE_INVALID),
            CaptureError::Commit(error) => return error.clone(),
            CaptureError::Duplicate(id) => RuleId::Function(*id),
            CaptureError::DuplicateMapping(name) => {
                let id = self
                    .runtime
                    .config
                    .custom_mappings
                    .iter()
                    .find(|m| m.name == *name)
                    .map(|m| m.id)
                    .or_else(|| self.mapping_draft.as_ref().map(|draft| draft.mapping.id));
                let Some(id) = id else {
                    return self.tr(keys::CAPTURE_INVALID);
                };
                RuleId::Mapping(id)
            }
        };
        let (owner, scope) = self.conflict_owner(rule);
        rust_i18n::t!(
            keys::CAPTURE_DUPLICATE,
            locale = self.locale(),
            owner = owner,
            scope = scope
        )
        .into_owned()
    }

    pub fn sync_mapping_rows(&self, ui: &mut Presentation) {
        ui.mapping.rows = self
            .runtime
            .config
            .custom_mappings
            .iter()
            .map(|mapping| MappingRow {
                id: mapping.id.to_string(),
                name: mapping.name.clone(),
                enabled: mapping.enabled,
                input: mapping
                    .shortcuts
                    .iter()
                    .map(|shortcut| input::shortcut_labels(self.locale(), shortcut))
                    .collect(),
                output: self.mapping_output_keys(mapping.output),
                scope: self.mapping_scope_label(Some(&mapping.groups)),
            })
            .collect();
        self.sync_output_options(ui);
        if let Some(output) = output_from_choice(&ui.mapping.selected_output.clone().value) {
            ui.mapping.selected_output = output_option(self.locale(), output);
        }
        self.sync_mapping_draft(ui);
    }

    fn sync_output_options(&self, ui: &mut Presentation) {
        ui.mapping.output_options = output_options(self.locale(), "");
    }

    pub fn mapping_output_label(&self, output: MappingOutput) -> String {
        let mut keys = self.mapping_output_keys(output);
        for key in &mut keys {
            if key == "Win" {
                *key = "Win / Command".into();
            }
        }
        keys.join("+")
    }

    fn mapping_output_keys(&self, output: MappingOutput) -> Vec<String> {
        let mut keys = if let MappingOutput::Keyboard { modifiers, .. } = output {
            input::modifier_labels(ModifierSet {
                ctrl: modifiers & 1 != 0,
                shift: modifiers & 2 != 0,
                alt: modifiers & 4 != 0,
                win: modifiers & 8 != 0,
            })
        } else {
            Vec::new()
        };
        keys.push(output_option(self.locale(), output).label);
        keys
    }
}

fn with_ui_modifiers(mut output: MappingOutput, ui: &mut Presentation) -> MappingOutput {
    if let MappingOutput::Keyboard { modifiers, .. } = &mut output {
        *modifiers = u8::from(ui.mapping.ctrl)
            | (u8::from(ui.mapping.shift) << 1)
            | (u8::from(ui.mapping.alt) << 2)
            | (u8::from(ui.mapping.meta) << 3);
    }
    output
}

fn keyboard_option(locale: &str, key: u8, usage: u8) -> MappingOutputOption {
    MappingOutputOption {
        label: platform::key_name(key),
        value: format!("key/{usage}"),
        primary: Some(InputCode::Key(key)),
        category: rust_i18n::t!(keys::INPUT_KEYBOARD, locale = locale).into_owned(),
    }
}

fn output_option(locale: &str, output: MappingOutput) -> MappingOutputOption {
    match output {
        MappingOutput::Keyboard { usage, .. } => mapping::output_keys()
            .into_iter()
            .find_map(|(key, value)| (value == usage).then(|| keyboard_option(locale, key, usage)))
            .unwrap_or_default(),
        MappingOutput::Mouse { button } => MappingOutputOption {
            label: input::mouse_button_label(locale, button),
            value: format!("mouse/{}", button as usize),
            primary: Some(InputCode::Mouse(button)),
            category: rust_i18n::t!(keys::INPUT_MOUSE, locale = locale).into_owned(),
        },
    }
}

fn output_options(locale: &str, filter: &str) -> Vec<MappingOutputOption> {
    let filter = filter.trim().to_lowercase();
    mapping::output_keys()
        .into_iter()
        .map(|(key, usage)| keyboard_option(locale, key, usage))
        .chain(
            MouseButton::ALL
                .into_iter()
                .map(|button| output_option(locale, MappingOutput::Mouse { button })),
        )
        .filter(|option| {
            format!("{} {}", option.category, option.label)
                .to_lowercase()
                .contains(&filter)
        })
        .collect()
}

fn output_from_choice(value: &str) -> Option<MappingOutput> {
    if let Some(usage) = value.strip_prefix("key/") {
        let output = MappingOutput::Keyboard {
            usage: usage.parse().ok()?,
            modifiers: 0,
        };
        return output.valid().then_some(output);
    }
    let index: usize = value.strip_prefix("mouse/")?.parse().ok()?;
    MouseButton::ALL
        .get(index)
        .map(|button| MappingOutput::Mouse { button: *button })
}

fn new_mapping_id(mappings: &[CustomMapping]) -> u64 {
    (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros()
        .min(u128::from(u64::MAX)) as u64)
        .max(
            mappings
                .iter()
                .map(|mapping| mapping.id)
                .max()
                .unwrap_or(0)
                .saturating_add(1),
        )
}

fn unique_mapping_name(base: &str, mappings: &[CustomMapping]) -> String {
    let base: String = base.trim().chars().take(80).collect();
    let exists = |name: &str| {
        mappings
            .iter()
            .any(|mapping| mapping.name.trim().to_lowercase() == name.to_lowercase())
    };
    if !exists(&base) {
        return base;
    }
    for index in 2.. {
        let suffix = format!(" ({index})");
        let name = format!(
            "{}{}",
            base.chars().take(80 - suffix.len()).collect::<String>(),
            suffix
        );
        if !exists(&name) {
            return name;
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests;
