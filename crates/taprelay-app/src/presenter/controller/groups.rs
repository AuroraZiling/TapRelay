use super::*;
use crate::presenter::presentation::{ForegroundAppGroupRow, ForegroundAppRow, input};
use std::collections::BTreeSet;
use taprelay_core::foreground_app::{ForegroundAppRules, executable_identity};
mod draft;
mod icons;
pub use draft::GroupDraft;
pub use icons::IconCache;

impl Controller {
    pub(super) fn latest_group_rules(&self) -> &ForegroundAppRules {
        self.queued_group_rules
            .as_ref()
            .or(self.pending_group_rules.as_ref())
            .unwrap_or(&self.runtime.config.foreground_app_rules)
    }

    pub(super) fn group_edits_locked(&self) -> bool {
        self.exit.is_some()
            || self.updates.committing()
            || self.recording()
            || self.runtime.stopped()
            || self.runtime.non_rule_edits_blocked()
    }

    fn commit_group_rules(
        &mut self,
        ui: &mut Presentation,
        candidate: ForegroundAppRules,
        direct_delete: bool,
    ) -> Result<()> {
        self.validate_foreground_app_rules(&candidate)?;
        if self.pending_group_rules.is_some() {
            self.queued_group_rules = Some(candidate);
            if direct_delete {
                self.direct_group_delete_pending = true;
            }
        } else {
            self.runtime
                .set_foreground_app_rules(candidate.clone(), &self.path)?;
            self.pending_group_rules = Some(candidate);
            self.direct_group_delete_pending = direct_delete;
        }
        ui.groups.saving = true;
        ui.groups.error.clear();
        ui.groups.form_error.clear();
        self.sync_foreground_app_groups(ui);
        self.sync_selected_group_state(ui);
        Ok(())
    }

    pub(super) fn ensure_group_selected(&mut self, ui: &mut Presentation) {
        let next = self
            .latest_group_rules()
            .groups
            .iter()
            .next()
            .map(|(id, group)| (id.clone(), group.name.clone()));
        match next {
            None => {
                ui.groups.selected_id.clear();
                ui.groups.selected_name.clear();
                ui.groups.foreground_apps.clear();
                ui.groups.running.clear();
                ui.groups.editor_open = false;
                ui.groups.choosing_running = false;
            }
            Some((first_id, first_name)) => {
                if ui.groups.selected_id.is_empty()
                    || !self
                        .latest_group_rules()
                        .groups
                        .contains_key(&ui.groups.selected_id)
                {
                    ui.groups.selected_id = first_id;
                    ui.groups.selected_name = first_name;
                    ui.groups.choosing_running = false;
                }
                ui.groups.editor_open = true;
                self.sync_selected_group_state(ui);
            }
        }
    }

    fn sync_selected_group_state(&self, ui: &mut Presentation) {
        ui.groups.foreground_apps = self
            .latest_group_rules()
            .groups
            .get(&ui.groups.selected_id)
            .map(|group| {
                group
                    .foreground_apps
                    .iter()
                    .cloned()
                    .map(foreground_app_row)
                    .collect()
            })
            .unwrap_or_default();
    }

    pub(super) fn flush_pending_rename(
        &mut self,
        ui: &mut Presentation,
        strict: bool,
    ) -> Result<()> {
        if ui.groups.selected_id.is_empty() {
            return Ok(());
        }
        let Some(saved_name) = self
            .latest_group_rules()
            .groups
            .get(&ui.groups.selected_id)
            .map(|g| g.name.clone())
        else {
            return Ok(());
        };
        let trimmed = ui.groups.selected_name.trim().to_owned();
        if trimmed == saved_name {
            ui.groups.selected_name = trimmed;
            ui.groups.form_error.clear();
            return Ok(());
        }
        if trimmed.is_empty() {
            if strict {
                bail!(self.tr(keys::GROUPS_NAME_REQUIRED));
            }
            ui.groups.selected_name = saved_name;
            ui.groups.form_error.clear();
            return Ok(());
        }
        let mut candidate = self.latest_group_rules().clone();
        if let Some(group) = candidate.groups.get_mut(&ui.groups.selected_id) {
            group.name = trimmed.clone();
        }
        match self.commit_group_rules(ui, candidate, false) {
            Ok(()) => {
                ui.groups.selected_name = trimmed;
                Ok(())
            }
            Err(err) => {
                if strict {
                    Err(err)
                } else {
                    ui.groups.selected_name = saved_name;
                    ui.groups.form_error.clear();
                    Ok(())
                }
            }
        }
    }

    pub fn save_function_scope(
        &mut self,
        ui: &mut Presentation,
        id: FunctionId,
        groups: std::collections::BTreeSet<String>,
    ) -> Result<()> {
        let current = self
            .runtime
            .config
            .foreground_app_rules
            .assignments
            .get(&id)
            .cloned()
            .unwrap_or_default();
        if current == groups {
            return Ok(());
        }
        let mut rules = self.runtime.config.foreground_app_rules.clone();
        if groups.is_empty() {
            rules.assignments.remove(&id);
        } else {
            rules.assignments.insert(id, groups.clone());
        }
        self.validate_foreground_app_rules(&rules)?;
        self.runtime.set_function_scope(id, groups, &self.path)?;
        ui.groups.error = "".into();
        Ok(())
    }

    fn validate_foreground_app_rules(&self, rules: &ForegroundAppRules) -> Result<()> {
        anyhow::ensure!(rules.valid(), self.tr(keys::GROUPS_INVALID));
        if let Some((first, second)) = rules.conflict(&self.runtime.config.functions) {
            bail!(
                "{}: {} / {}",
                self.tr(keys::GROUPS_CONFLICT),
                self.tr(function::function_definition(first).name_key),
                self.tr(function::function_definition(second).name_key)
            );
        }
        let mut mappings = self.runtime.config.custom_mappings.clone();
        for mapping in &mut mappings {
            mapping.groups.retain(|id| rules.groups.contains_key(id));
        }
        if let Some((first, second)) =
            taprelay_core::mapping::conflict(&self.runtime.config.functions, rules, &mappings)
        {
            let name = |id| match id {
                taprelay_core::mapping::RuleId::Function(id) => {
                    self.tr(function::function_definition(id).name_key)
                }
                taprelay_core::mapping::RuleId::Mapping(id) => mappings
                    .iter()
                    .find(|mapping| mapping.id == id)
                    .map_or_else(String::new, |mapping| mapping.name.clone()),
            };
            bail!(
                "{}: {} / {}",
                self.tr(keys::GROUPS_CONFLICT),
                name(first),
                name(second)
            );
        }
        Ok(())
    }

    pub(super) fn group_leave(&mut self, ui: &mut Presentation, next: Action) -> Result<bool> {
        let _ = self.flush_pending_rename(ui, false);
        if self.pending_group_rules.is_some() {
            self.pending_navigation = Some((next, String::new()));
            return Ok(false);
        }
        Ok(true)
    }

    pub fn group_command(
        &mut self,
        ui: &mut Presentation,
        command: &str,
        value: &str,
    ) -> Result<()> {
        if command == "cancel" {
            if ui.groups.confirming_delete {
                ui.groups.confirming_delete = false;
                ui.groups.delete_target_id.clear();
                ui.groups.form_error.clear();
            }
            return Ok(());
        }
        anyhow::ensure!(!self.group_edits_locked(), self.tr(keys::RUNTIME_BUSY));
        match command {
            "select" | "edit" => {
                if value == ui.groups.selected_id && ui.groups.editor_open {
                    return Ok(());
                }
                self.flush_pending_rename(ui, false)?;
                let name = self
                    .latest_group_rules()
                    .groups
                    .get(value)
                    .map(|g| g.name.clone())
                    .context(self.tr(keys::GROUPS_INVALID))?;
                self.foreground_app_icons.borrow_mut().refresh();
                ui.groups.selected_id = value.to_owned();
                ui.groups.selected_name = name;
                ui.groups.editor_open = true;
                ui.groups.choosing_running = false;
                ui.groups.confirming_delete = false;
                ui.groups.delete_target_id.clear();
                ui.groups.error.clear();
                ui.groups.form_error.clear();
                self.sync_selected_group_state(ui);
            }
            "create" => {
                self.flush_pending_rename(ui, false)?;
                self.foreground_app_icons.borrow_mut().refresh();
                let prev_keys: BTreeSet<String> =
                    self.latest_group_rules().groups.keys().cloned().collect();
                let draft = GroupDraft::new(
                    self.latest_group_rules(),
                    &self.tr(keys::GROUPS_DEFAULT_NAME),
                );
                let candidate = draft.candidate(self.latest_group_rules(), &draft.group.name);
                let new_id = candidate
                    .groups
                    .keys()
                    .find(|k| !prev_keys.contains(*k))
                    .cloned()
                    .context(self.tr(keys::GROUPS_INVALID))?;
                self.commit_group_rules(ui, candidate, false)?;
                ui.groups.selected_id = new_id;
                ui.groups.selected_name = draft.group.name;
                ui.groups.editor_open = true;
                ui.groups.confirming_delete = false;
                ui.groups.delete_target_id.clear();
                ui.groups.focus_request += 1;
                self.sync_selected_group_state(ui);
                self.group_command(ui, "running", "")?;
            }
            "rename" | "save" => {
                self.flush_pending_rename(ui, true)?;
            }
            "revert-name" => {
                if let Some(name) = self
                    .latest_group_rules()
                    .groups
                    .get(&ui.groups.selected_id)
                    .map(|g| g.name.clone())
                {
                    ui.groups.selected_name = name;
                }
                ui.groups.form_error.clear();
            }
            "request-delete" => {
                let rules = self.latest_group_rules();
                anyhow::ensure!(
                    rules.groups.contains_key(value),
                    self.tr(keys::GROUPS_INVALID)
                );
                let changes = self
                    .group_bindings(value)
                    .map(|(name, scopes)| {
                        let remaining = scopes
                            .iter()
                            .filter(|id| *id != value)
                            .map(|id| rules.groups[id].name.as_str())
                            .collect::<Vec<_>>();
                        let scope = if remaining.is_empty() {
                            self.tr(keys::COMMON_ALL_APPS)
                        } else {
                            rust_i18n::t!(
                                keys::GROUPS_DELETE_REMAINING,
                                locale = self.locale(),
                                groups = remaining.join(" / ")
                            )
                            .into_owned()
                        };
                        format!("{name} → {scope}")
                    })
                    .collect::<Vec<_>>();
                if changes.is_empty() {
                    return self.delete_group(ui, value, true);
                }
                ui.groups.delete_target_id = value.into();
                ui.groups.deletion_warning = changes.join("\n");
                ui.groups.confirming_delete = true;
                ui.groups.form_error.clear();
            }
            "delete" => {
                anyhow::ensure!(ui.groups.confirming_delete, "Delete confirmation required");
                let target_id = ui.groups.delete_target_id.clone();
                self.delete_group(ui, &target_id, false)?;
            }
            "running" => {
                anyhow::ensure!(
                    !ui.groups.selected_id.is_empty()
                        && self
                            .latest_group_rules()
                            .groups
                            .contains_key(&ui.groups.selected_id),
                    self.tr(keys::GROUPS_INVALID)
                );
                ui.groups.running = self
                    .running_app_paths()?
                    .into_iter()
                    .map(foreground_app_row)
                    .collect();
                ui.groups.choosing_running = true;
            }
            "show-selected" => ui.groups.choosing_running = false,
            "picked" | "add" => {
                let selected_id = ui.groups.selected_id.clone();
                anyhow::ensure!(
                    !selected_id.is_empty()
                        && self.latest_group_rules().groups.contains_key(&selected_id),
                    self.tr(keys::GROUPS_INVALID)
                );
                let path = crate::platform::foreground_apps::identity_for_selection(value)?;
                anyhow::ensure!(
                    taprelay_core::foreground_app::valid_executable(&path),
                    self.tr(keys::GROUPS_INVALID)
                );
                let mut candidate = self.latest_group_rules().clone();
                let group = candidate
                    .groups
                    .get_mut(&selected_id)
                    .context(self.tr(keys::GROUPS_INVALID))?;
                let id_key = executable_identity(&path);
                if !group
                    .foreground_apps
                    .iter()
                    .any(|other| executable_identity(other) == id_key)
                {
                    group.foreground_apps.push(path);
                    self.commit_group_rules(ui, candidate, false)?;
                }
                if command == "picked" {
                    ui.groups.choosing_running = false;
                    ui.groups.form_error.clear();
                }
            }
            "remove" => {
                let selected_id = ui.groups.selected_id.clone();
                let identity = executable_identity(value);
                let mut candidate = self.latest_group_rules().clone();
                let group = candidate
                    .groups
                    .get_mut(&selected_id)
                    .context(self.tr(keys::GROUPS_INVALID))?;
                let before = group.foreground_apps.len();
                group
                    .foreground_apps
                    .retain(|path| executable_identity(path) != identity);
                if group.foreground_apps.len() != before {
                    self.commit_group_rules(ui, candidate, false)?;
                }
            }
            _ => bail!("Unknown application group command"),
        }
        Ok(())
    }

    fn delete_group(&mut self, ui: &mut Presentation, id: &str, direct_delete: bool) -> Result<()> {
        let keys: Vec<String> = self.latest_group_rules().groups.keys().cloned().collect();
        let pos = keys
            .iter()
            .position(|k| k == id)
            .context(self.tr(keys::GROUPS_INVALID))?;
        let next_id = keys
            .get(pos + 1)
            .or_else(|| pos.checked_sub(1).and_then(|i| keys.get(i)))
            .cloned()
            .unwrap_or_default();
        let mut candidate = self.latest_group_rules().clone();
        candidate.remove_group(id);
        let next_name = candidate
            .groups
            .get(&next_id)
            .map(|g| g.name.clone())
            .unwrap_or_default();
        self.commit_group_rules(ui, candidate, direct_delete)?;
        ui.groups.confirming_delete = false;
        ui.groups.delete_target_id.clear();
        if ui.groups.selected_id == id || ui.groups.selected_id.is_empty() {
            ui.groups.selected_id = next_id.clone();
            ui.groups.selected_name = next_name;
            ui.groups.editor_open = !next_id.is_empty();
            ui.groups.choosing_running = false;
            self.sync_selected_group_state(ui);
        }
        Ok(())
    }

    fn running_app_paths(&self) -> Result<Vec<String>> {
        let apps = self.desktop.running_apps()?;
        self.last_running_apps_revision
            .set(self.desktop.running_apps_revision());
        Ok(self.seed_running_apps(apps))
    }

    fn seed_running_apps(
        &self,
        apps: Vec<crate::platform::foreground_apps::RunningApp>,
    ) -> Vec<String> {
        let mut icons = self.foreground_app_icons.borrow_mut();
        apps.into_iter()
            .map(|app| {
                let identity = app.identity.clone();
                icons.seed(app);
                identity
            })
            .collect()
    }

    pub(super) fn sync_running_apps_refresh(&self, ui: &mut Presentation) {
        let revision = self.desktop.running_apps_revision();
        if revision == self.last_running_apps_revision.get() {
            return;
        }
        self.last_running_apps_revision.set(revision);
        let paths = self.seed_running_apps(self.desktop.cached_running_apps());
        if ui.groups.choosing_running && !ui.groups.selected_id.is_empty() {
            ui.groups.running = paths.into_iter().map(foreground_app_row).collect();
        }
    }

    pub fn sync_group_operation(&mut self, ui: &mut Presentation) {
        if !self.runtime.saving_foreground_app_rules()
            && let Some(expected) = self.pending_group_rules.take()
        {
            let direct_delete = std::mem::take(&mut self.direct_group_delete_pending);
            if self.runtime.take_foreground_app_rules_saved() == Some(true)
                && self.runtime.config.foreground_app_rules == expected
            {
                if let Some(next) = self.queued_group_rules.take() {
                    if let Err(error) = self
                        .runtime
                        .set_foreground_app_rules(next.clone(), &self.path)
                    {
                        self.pending_navigation = None;
                        ui.groups.saving = false;
                        self.sync_foreground_app_groups(ui);
                        self.ensure_group_selected(ui);
                        if let Some(name) = self
                            .runtime
                            .config
                            .foreground_app_rules
                            .groups
                            .get(&ui.groups.selected_id)
                            .map(|g| g.name.clone())
                        {
                            ui.groups.selected_name = name;
                        }
                        self.sync_selected_group_state(ui);
                        ui.groups.form_error = error.to_string();
                    } else {
                        self.pending_group_rules = Some(next);
                        self.direct_group_delete_pending = direct_delete;
                        ui.groups.saving = true;
                    }
                } else {
                    ui.groups.saving = false;
                    ui.groups.confirming_delete = false;
                    ui.groups.delete_target_id.clear();
                    self.sync_foreground_app_groups(ui);
                    self.ensure_group_selected(ui);
                    self.sync_selected_group_state(ui);
                    if let Err(error) = self.continue_navigation(ui) {
                        self.command_error(&error);
                    }
                }
            } else {
                self.queued_group_rules = None;
                self.pending_navigation = None;
                ui.groups.saving = false;
                self.sync_foreground_app_groups(ui);
                self.ensure_group_selected(ui);
                if let Some(name) = self
                    .runtime
                    .config
                    .foreground_app_rules
                    .groups
                    .get(&ui.groups.selected_id)
                    .map(|g| g.name.clone())
                {
                    ui.groups.selected_name = name;
                }
                self.sync_selected_group_state(ui);
                let message = self.tr(keys::COMMON_SAVE_FAILED);
                if direct_delete && !ui.groups.confirming_delete {
                    ui.groups.error = message;
                } else {
                    ui.groups.form_error = message;
                }
            }
        }
    }

    fn group_bindings<'a>(
        &'a self,
        group: &'a str,
    ) -> impl Iterator<Item = (String, &'a BTreeSet<String>)> {
        let config = &self.runtime.config;
        let functions = config
            .foreground_app_rules
            .assignments
            .iter()
            .filter(move |(_, scopes)| scopes.contains(group))
            .map(|(id, scopes)| {
                let function = &config.functions[id];
                let name = self.tr(function::function_definition(*id).name_key);
                (name, &function.shortcuts, function.enabled, scopes)
            });
        let mappings = config
            .custom_mappings
            .iter()
            .filter(move |mapping| mapping.groups.contains(group))
            .map(|m| (m.name.clone(), &m.shortcuts, m.enabled, &m.groups));
        functions
            .chain(mappings)
            .map(|(mut name, shortcuts, enabled, scopes)| {
                let keys = shortcuts
                    .iter()
                    .map(|s| input::shortcut_labels(self.locale(), s).join("+"))
                    .collect::<Vec<_>>()
                    .join(" / ");
                let show_keys = !keys.is_empty() && !name.starts_with(&format!("{keys} → "));
                match (show_keys, enabled) {
                    (true, true) => name.push_str(&format!(" ({keys})")),
                    (true, false) => {
                        let sep = if self.locale().starts_with("zh") {
                            "，"
                        } else {
                            ", "
                        };
                        name.push_str(&format!(" ({keys}{sep}{})", self.tr(keys::GROUPS_DISABLED)));
                    }
                    (false, false) => {
                        name.push_str(&format!(" ({})", self.tr(keys::GROUPS_DISABLED)))
                    }
                    (false, true) => {}
                }
                (name, scopes)
            })
    }

    pub fn sync_foreground_app_groups(&self, ui: &mut Presentation) {
        self.sync_scope_choices(ui);
        let rows = self
            .latest_group_rules()
            .groups
            .iter()
            .map(|(id, group)| {
                let binding_items: Vec<String> =
                    self.group_bindings(id).map(|(label, _)| label).collect();
                ForegroundAppGroupRow {
                    id: id.clone(),
                    name: group.name.clone(),
                    bindings: binding_items.join("  /  "),
                    binding_items,
                    count: group.foreground_apps.len() as i32,
                    count_label: rust_i18n::t!(
                        keys::GROUPS_COUNT,
                        locale = self.locale(),
                        count = group.foreground_apps.len()
                    )
                    .into_owned(),
                    foreground_apps: group
                        .foreground_apps
                        .iter()
                        .cloned()
                        .map(foreground_app_row)
                        .collect(),
                }
            })
            .collect::<Vec<_>>();
        ui.groups.groups = rows;
    }

    fn sync_scope_choices(&self, ui: &mut Presentation) {
        let rules = &self.runtime.config.foreground_app_rules;
        let selected = FunctionId::from_stable_id(&ui.groups.scope_function.clone())
            .and_then(|id| rules.assignments.get(&id));
        let mut options = vec![crate::presenter::presentation::ForegroundAppScopeOption {
            id: "".into(),
            name: self.tr(keys::COMMON_ALL_APPS),
            checked: selected.is_none(),
        }];
        options.extend(rules.groups.iter().map(|(id, group)| {
            crate::presenter::presentation::ForegroundAppScopeOption {
                id: id.clone(),
                name: group.name.clone(),
                checked: selected.is_some_and(|groups| groups.contains(id)),
            }
        }));
        ui.groups.scope_options = options;
    }
}

fn foreground_app_row(path: String) -> ForegroundAppRow {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string();
    ForegroundAppRow { path, name }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        platform::{
            desktop::{DesktopProxy, MainThreadDispatcher},
            foreground_apps::RunningApp,
        },
        presenter::controller::startup_tests::{controller, ready},
    };
    use std::sync::Arc;

    #[cfg(windows)]
    #[test]
    fn windows_discovers_running_apps_only_when_the_picker_opens() {
        let (mut app, _dir) = controller(ready());
        let proxy = DesktopProxy::new_for_test(Arc::new(|job| job()), || Ok(()), Arc::new(|_| {}));
        app.desktop = Shell::Proxy(proxy.clone());
        proxy.poll_system();
        assert_eq!(proxy.running_apps_revision(), 0);

        let mut ui = Presentation::default();
        app.runtime.config.foreground_app_rules.groups.insert(
            "work".into(),
            taprelay_core::foreground_app::ForegroundAppGroup {
                name: "Work".into(),
                foreground_apps: Vec::new(),
            },
        );
        app.group_command(&mut ui, "edit", "work").unwrap();
        assert_eq!(proxy.running_apps_revision(), 0);
        app.group_command(&mut ui, "running", "").unwrap();
        assert_eq!(proxy.running_apps_revision(), 1);
        assert_eq!(ui.groups.running.len(), proxy.cached_running_apps().len());

        app.group_command(&mut ui, "cancel", "").unwrap();
        app.group_command(&mut ui, "create", "").unwrap();
        assert!(ui.groups.choosing_running);
        assert_eq!(proxy.running_apps_revision(), 2);
    }

    #[test]
    fn selection_and_refresh_keep_running_apps_in_place_across_equivalent_paths() {
        let (mut app, _dir) = controller(ready());
        let mut ui = Presentation::default();
        let Shell::Headless { running_apps, .. } = &mut app.desktop else {
            unreachable!()
        };
        let path = r"C:\Apps\Editor.exe";
        let alias = "c:/apps/EDITOR.exe";
        running_apps.extend([path.to_owned(), r"C:\Apps\Player.exe".to_owned()]);
        app.group_command(&mut ui, "create", "").unwrap();
        let running = ui.groups.running.clone();
        assert_eq!(running.len(), 2);

        app.group_command(&mut ui, "add", alias).unwrap();
        app.group_command(&mut ui, "add", path).unwrap();
        assert_eq!(ui.groups.foreground_apps.len(), 1);
        assert_eq!(ui.groups.running, running);
        app.group_command(&mut ui, "running", "").unwrap();
        assert_eq!(ui.groups.running, running);
        app.group_command(&mut ui, "remove", path).unwrap();
        assert!(ui.groups.foreground_apps.is_empty());
        assert_eq!(ui.groups.running, running);
    }

    #[test]
    fn async_desktop_proxy_running_apps_refresh_merges_into_open_picker_on_sync() {
        let (mut app, _dir) = controller(ready());
        let dispatcher: MainThreadDispatcher = Arc::new(|_job| {});
        let proxy = DesktopProxy::new(
            dispatcher,
            ["Open".into(), "Start".into(), "Stop".into(), "Quit".into()],
        );
        app.desktop = Shell::Proxy(proxy.clone());
        app.last_running_apps_revision
            .set(app.desktop.running_apps_revision());
        app.passed = true;

        let mut ui = Presentation::default();
        let existing = if cfg!(target_os = "macos") {
            "bundle:com.apple.Safari"
        } else {
            r"C:\Apps\Existing.exe"
        };
        let fresh = if cfg!(target_os = "macos") {
            "bundle:com.apple.Music"
        } else {
            r"C:\Apps\Fresh.exe"
        };

        app.runtime.config.foreground_app_rules.groups.insert(
            "media".into(),
            taprelay_core::foreground_app::ForegroundAppGroup {
                name: "Media".into(),
                foreground_apps: vec![existing.into()],
            },
        );
        ui.groups.selected_id = "media".into();
        ui.groups.editor_open = true;
        ui.groups.choosing_running = true;

        proxy.publish_running_apps_for_test(vec![
            RunningApp {
                identity: existing.into(),
                name: Some("Existing".into()),
                path: None,
            },
            RunningApp {
                identity: fresh.into(),
                name: Some("Fresh".into()),
                path: None,
            },
        ]);
        app.sync(&mut ui);
        assert_eq!(ui.groups.running.len(), 2);
        assert_eq!(ui.groups.running[0].path, existing);
        assert_eq!(ui.groups.running[1].path, fresh);
    }
}
