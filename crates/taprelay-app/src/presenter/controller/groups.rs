use super::*;
use crate::presenter::presentation::{ForegroundAppGroupRow, ForegroundAppRow, input};
use std::collections::BTreeSet;
use taprelay_core::foreground_app::{ForegroundAppRules, executable_identity};
mod draft;
mod icons;
pub use draft::GroupDraft;
pub use icons::IconCache;

impl Controller {
    pub fn save_foreground_app_rules(
        &mut self,
        ui: &mut Presentation,
        rules: ForegroundAppRules,
    ) -> Result<()> {
        self.validate_foreground_app_rules(&rules)?;
        self.runtime.set_foreground_app_rules(rules, &self.path)?;
        ui.groups.error = "".into();
        Ok(())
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
        let Some(draft) = &self.group_draft else {
            return Ok(true);
        };
        if self.pending_group_rules.is_some() || ui.groups.leave_open {
            return Ok(false);
        }
        let rules = &self.runtime.config.foreground_app_rules;
        if draft
            .id
            .as_ref()
            .and_then(|id| rules.groups.get(id))
            .is_some_and(|saved| {
                saved.name == ui.groups.selected_name.trim()
                    && saved.foreground_apps == draft.group.foreground_apps
            })
        {
            self.close_group_view(ui);
            return Ok(true);
        }
        if self.recording() {
            self.cancel_capture()?;
        }
        if self.hidden {
            self.show_window(ui)?;
        }
        self.pending_navigation = Some((next, String::new()));
        ui.mode = 2;
        ui.page = 4;
        ui.groups.leave_open = true;
        Ok(false)
    }

    pub fn group_command(
        &mut self,
        ui: &mut Presentation,
        command: &str,
        value: &str,
    ) -> Result<()> {
        if ui.groups.leave_open {
            match command {
                "stay" => {
                    ui.groups.leave_open = false;
                    self.pending_navigation = None;
                    return Ok(());
                }
                "discard" => {
                    ui.groups.leave_open = false;
                    self.close_group_view(ui);
                    return self.continue_navigation(ui);
                }
                "save-leave" => {
                    ui.groups.leave_open = false;
                    let result = self.group_command(ui, "save", "");
                    if result.is_err() {
                        self.pending_navigation = None;
                    }
                    return result;
                }
                _ => return Ok(()),
            }
        }
        if command == "cancel" {
            if self.pending_group_rules.is_none() {
                self.close_group_view(ui);
            }
            return Ok(());
        }
        anyhow::ensure!(!self.editor_locked(), self.tr(keys::RUNTIME_BUSY));
        let rules = &self.runtime.config.foreground_app_rules;
        match command {
            "create" | "edit" => {
                self.foreground_app_icons.borrow_mut().refresh();
                #[cfg(target_os = "macos")]
                if command == "edit" {
                    self.running_app_paths()?;
                }
                let draft = if command == "create" {
                    GroupDraft::new(rules, &self.tr(keys::GROUPS_DEFAULT_NAME))
                } else {
                    GroupDraft::edit(rules, value).context(self.tr(keys::GROUPS_INVALID))?
                };
                ui.groups.selected_id = draft.id.clone().unwrap_or_default();
                ui.groups.selected_name = draft.group.name.clone();
                self.group_draft = Some(draft);
                self.sync_group_draft(ui);
                self.open_group_view(ui, false);
                if command == "create" {
                    ui.groups.running = Vec::new();
                    ui.groups.choosing_running = true;
                    self.group_command(ui, "running", "")?;
                }
            }
            "save" => {
                let name = ui.groups.selected_name.clone();
                anyhow::ensure!(!name.trim().is_empty(), self.tr(keys::GROUPS_NAME_REQUIRED));
                let draft = self
                    .group_draft
                    .as_ref()
                    .context(self.tr(keys::GROUPS_INVALID))?;
                let candidate = draft.candidate(rules, &name);
                self.save_foreground_app_rules(ui, candidate.clone())?;
                self.pending_group_rules = Some(candidate);
                ui.groups.saving = true;
                ui.groups.form_error = "".into();
            }
            "request-delete" => {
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
                    return self.delete_group(ui, value);
                }
                ui.groups.selected_id = value.into();
                ui.groups.selected_name = rules.groups[value].name.clone();
                ui.groups.deletion_warning = changes.join("\n");
                self.group_draft = None;
                self.open_group_view(ui, true);
            }
            "delete" => {
                anyhow::ensure!(ui.groups.confirming_delete, "Delete confirmation required");
                self.delete_group(ui, &ui.groups.selected_id.clone())?;
            }
            "running" => {
                anyhow::ensure!(self.group_draft.is_some(), self.tr(keys::GROUPS_INVALID));
                ui.groups.running = self
                    .running_app_paths()?
                    .into_iter()
                    .map(foreground_app_row)
                    .collect();
                ui.groups.choosing_running = true;
            }
            "show-selected" => ui.groups.choosing_running = false,
            "picked" | "add" => {
                let path = crate::platform::foreground_apps::identity_for_selection(value)?;
                anyhow::ensure!(
                    taprelay_core::foreground_app::valid_executable(&path),
                    self.tr(keys::GROUPS_INVALID)
                );
                let error = self.tr(keys::GROUPS_INVALID);
                self.group_draft.as_mut().context(error)?.add(path);
                self.sync_group_draft(ui);
                if command == "picked" {
                    ui.groups.choosing_running = false;
                    ui.groups.form_error.clear();
                }
            }
            "remove" => {
                let error = self.tr(keys::GROUPS_INVALID);
                let identity = executable_identity(value);
                self.group_draft
                    .as_mut()
                    .context(error)?
                    .group
                    .foreground_apps
                    .retain(|path| executable_identity(path) != identity);
                self.sync_group_draft(ui);
            }
            _ => bail!("Unknown application group command"),
        }
        Ok(())
    }

    fn delete_group(&mut self, ui: &mut Presentation, id: &str) -> Result<()> {
        let mut candidate = self.runtime.config.foreground_app_rules.clone();
        candidate.remove_group(id);
        self.save_foreground_app_rules(ui, candidate.clone())?;
        self.pending_group_rules = Some(candidate);
        ui.groups.saving = true;
        ui.groups.form_error.clear();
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
        if ui.groups.choosing_running && self.group_draft.is_some() {
            ui.groups.running = paths.into_iter().map(foreground_app_row).collect();
        }
    }

    fn open_group_view(&self, ui: &mut Presentation, deleting: bool) {
        ui.groups.error = "".into();
        ui.groups.form_error = "".into();
        ui.groups.confirming_delete = deleting;
        ui.groups.choosing_running = false;
        ui.groups.saving = false;
        if deleting {
            ui.groups.confirming_delete = true;
        } else {
            {
                ui.page = 4;
                ui.groups.editor_open = true;
                ui.groups.focus_request += 1;
            };
        }
    }

    fn close_group_view(&mut self, ui: &mut Presentation) {
        if ui.groups.confirming_delete {
            ui.groups.confirming_delete = false;
        }
        ui.groups.editor_open = false;
        self.group_draft = None;

        ui.groups.saving = false;
        ui.groups.confirming_delete = false;
        ui.groups.form_error = "".into();
        ui.groups.foreground_apps = Vec::new();
        ui.groups.running = Vec::new();
    }

    pub fn sync_group_operation(&mut self, ui: &mut Presentation) {
        if !self.runtime.busy()
            && let Some(expected) = self.pending_group_rules.take()
        {
            if self.runtime.take_foreground_app_rules_saved() == Some(true)
                && self.runtime.config.foreground_app_rules == expected
            {
                self.close_group_view(ui);
                if let Err(error) = self.continue_navigation(ui) {
                    self.command_error(&error);
                }
            } else {
                self.pending_navigation = None;
                ui.groups.saving = false;
                let message = self.tr(keys::COMMON_SAVE_FAILED);
                if ui.groups.editor_open || ui.groups.confirming_delete {
                    ui.groups.form_error = message;
                } else {
                    ui.groups.error = message;
                }
            }
        }
    }

    fn sync_group_draft(&self, ui: &mut Presentation) {
        let foreground_apps = self
            .group_draft
            .as_ref()
            .map(|draft| {
                draft
                    .group
                    .foreground_apps
                    .iter()
                    .cloned()
                    .map(foreground_app_row)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        ui.groups.foreground_apps = foreground_apps;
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
                if !keys.is_empty() && !name.starts_with(&format!("{keys} → ")) {
                    name.push_str(&format!(" ({keys})"));
                }
                if !enabled {
                    name.push_str(&format!(" · {}", self.tr(keys::GROUPS_DISABLED)));
                }
                (name, scopes)
            })
    }

    pub fn sync_foreground_app_groups(&self, ui: &mut Presentation) {
        self.sync_scope_choices(ui);
        let rows = self
            .runtime
            .config
            .foreground_app_rules
            .groups
            .iter()
            .map(|(id, group)| ForegroundAppGroupRow {
                id: id.clone(),
                name: group.name.clone(),
                bindings: self
                    .group_bindings(id)
                    .map(|(label, _)| label)
                    .collect::<Vec<_>>()
                    .join("  /  "),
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

        app.group_draft = Some(GroupDraft {
            id: None,
            group: taprelay_core::foreground_app::ForegroundAppGroup {
                name: "Media".into(),
                foreground_apps: vec![existing.into()],
            },
        });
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
