use super::*;

#[test]
fn missing_options_use_application_defaults_and_preserve_explicit_values() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    for (options, expected) in [
        (serde_json::json!({}), Options::default()),
        (
            serde_json::json!({
                "passthrough_overlay": false,
                "passthrough_mouse_percent": 75,
                "auto_listen": false,
                "theme": "dark"
            }),
            Options {
                passthrough_overlay: false,
                passthrough_mouse_percent: 75,
                auto_listen: false,
                theme: Theme::Dark,
                ..Options::default()
            },
        ),
    ] {
        let mut json = serde_json::to_value(Config::default()).unwrap();
        json["options"] = options;
        let bytes = serde_json::to_vec(&json).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!(
            serde_json::to_value(config.options).unwrap(),
            serde_json::to_value(expected).unwrap()
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn invalid_options_are_rejected_instead_of_replaced_with_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    for options in [
        serde_json::json!({ "passthrough_overlay": null }),
        serde_json::json!({ "passthrough_overlay": "true" }),
        serde_json::json!({ "passthrough_mouse_percent": 0 }),
        serde_json::json!({ "passthrough_mouse_percent": 101 }),
        serde_json::json!({ "language": "Chinese" }),
        serde_json::json!({ "language": "de" }),
        serde_json::json!({ "unknown_setting": true }),
        serde_json::json!({ "skipped_update_version": "v1.0.1-beta" }),
        serde_json::json!({ "auto_check_updates": "false" }),
    ] {
        let mut json = serde_json::to_value(Config::default()).unwrap();
        json["options"] = options;
        let bytes = serde_json::to_vec(&json).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        assert!(Config::load(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn sidebar_defaults_expanded_for_old_configs_and_round_trips_both_states() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut json = serde_json::to_value(Config::default()).unwrap();
    json["options"]
        .as_object_mut()
        .unwrap()
        .remove("sidebar_collapsed");
    let bytes = serde_json::to_vec(&json).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let mut config = Config::load(&path).unwrap();
    assert!(!config.options.sidebar_collapsed);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    for collapsed in [true, false] {
        config.options.sidebar_collapsed = collapsed;
        config.save(&path).unwrap();
        assert_eq!(
            Config::load(&path).unwrap().options.sidebar_collapsed,
            collapsed
        );
    }
}

#[test]
fn overlay_defaults_on_for_old_configs_and_disabled_setting_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut json = serde_json::to_value(Config::default()).unwrap();
    json["options"]
        .as_object_mut()
        .unwrap()
        .remove("passthrough_overlay");
    let bytes = serde_json::to_vec(&json).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let mut config = Config::load(&path).unwrap();
    assert!(config.options.passthrough_overlay);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    config.options.passthrough_overlay = false;
    config.save(&path).unwrap();
    assert!(!Config::load(&path).unwrap().options.passthrough_overlay);
}

#[test]
fn old_configs_remain_global_and_groups_round_trip_without_rewriting_input() {
    use taprelay_core::{foreground_app::ForegroundAppGroup, function::FunctionId};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut json = serde_json::to_value(Config::default()).unwrap();
    json.as_object_mut().unwrap().remove("foreground_app_rules");
    let bytes = serde_json::to_vec(&json).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let mut config = Config::load(&path).unwrap();
    assert!(config.foreground_app_rules.assignments.is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    config.foreground_app_rules.groups.insert(
        "games".into(),
        ForegroundAppGroup {
            name: "游戏".into(),
            foreground_apps: vec![r"C:\Games\game.exe".into()],
        },
    );
    config
        .foreground_app_rules
        .assignments
        .insert(FunctionId::MediaPlayPause, ["games".into()].into());
    config.save(&path).unwrap();
    let saved = Config::load(&path).unwrap();
    assert_eq!(saved.foreground_app_rules, config.foreground_app_rules);
    config.foreground_app_rules.groups.remove("games");
    assert!(config.save(&path).is_err());
    assert_eq!(
        Config::load(&path).unwrap().foreground_app_rules,
        saved.foreground_app_rules
    );
}

#[test]
fn mouse_report_rate_defaults_for_old_configs_and_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut json = serde_json::to_value(Config::default()).unwrap();
    json["options"]
        .as_object_mut()
        .unwrap()
        .remove("passthrough_mouse_report_rate");
    let bytes = serde_json::to_vec(&json).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let mut config = Config::load(&path).unwrap();
    assert_eq!(config.options.passthrough_mouse_report_rate, 0);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    for hz in taprelay_core::passthrough::MOUSE_REPORT_RATES {
        config.options.passthrough_mouse_report_rate = hz;
        config.save(&path).unwrap();
        assert_eq!(
            Config::load(&path)
                .unwrap()
                .options
                .passthrough_mouse_report_rate,
            hz
        );
    }
    for hz in [1, 124, 1001, u16::MAX] {
        config.options.passthrough_mouse_report_rate = hz;
        assert!(config.validate().is_err());
    }
}

#[test]
fn loading_removes_only_standalone_primary_mouse_bindings() {
    use taprelay_core::{
        function::{FunctionConfig, FunctionId, ModifierSet, Shortcut},
        input::MouseButton,
    };

    for button in [MouseButton::Left, MouseButton::Right] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut config = Config::default();
        let retained = Shortcut::mouse(ModifierSet::from_keys([0x11]), button);
        config.functions.insert(
            FunctionId::MediaNext,
            FunctionConfig {
                enabled: true,
                shortcuts: vec![
                    Shortcut::mouse(ModifierSet::empty(), button),
                    retained.clone(),
                ],
            },
        );
        assert!(config.save(&path).is_err());
        let bytes = serde_json::to_vec(&config).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let loaded = Config::load(&path).unwrap();
        let function = &loaded.functions[&FunctionId::MediaNext];
        assert!(function.enabled);
        assert_eq!(function.shortcuts, vec![retained]);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        loaded.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap().functions, loaded.functions);
    }
}
#[test]
fn invalid_config_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("config.json");
    std::fs::write(&p, "{\"verified\":true}").unwrap();
    assert!(Config::load(&p).is_err());
    assert_eq!(std::fs::read_to_string(p).unwrap(), "{\"verified\":true}");
}

#[test]
fn theme_names_match_the_persisted_config() {
    // The settings page sends these names, so they must stay identical to
    // what serde writes; otherwise a click would change nothing on reload.
    for (name, theme) in [
        ("system", Theme::System),
        ("light", Theme::Light),
        ("dark", Theme::Dark),
    ] {
        assert_eq!(Theme::from_name(name), Some(theme));
        assert_eq!(
            serde_json::to_value(theme).unwrap(),
            serde_json::json!(name)
        );
    }
    assert_eq!(Theme::from_name("Dark"), None);
}

#[test]
fn language_choices_save_and_load_with_catalog_identifiers() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("config.json");
    for (name, language, serialized) in [
        ("system", Language::System, serde_json::json!("system")),
        (
            "zh-CN",
            Language::Locale("zh-CN".into()),
            serde_json::json!({ "locale": "zh-CN" }),
        ),
        (
            "en",
            Language::Locale("en".into()),
            serde_json::json!({ "locale": "en" }),
        ),
    ] {
        let mut config = Config::default();
        config.options.language = Language::from_name(name).unwrap();
        assert_eq!(config.options.language, language);
        assert_eq!(serde_json::to_value(&language).unwrap(), serialized);
        config.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap().options.language, language);
        if name != "system" {
            assert_eq!(language.locale(), name);
        }
    }
}

#[test]
fn legacy_language_values_migrate_on_load_and_save_as_catalog_identifiers() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("config.json");
    for schema in [3, 4] {
        for (legacy, locale) in [("chinese", "zh-CN"), ("english", "en")] {
            let mut json = serde_json::to_value(Config::default()).unwrap();
            json["schema"] = schema.into();
            json["options"] = serde_json::json!({ "language": legacy, "auto_listen": false });
            let original = serde_json::to_vec(&json).unwrap();
            std::fs::write(&path, &original).unwrap();

            let config = Config::load(&path).unwrap();
            assert_eq!(config.schema, 4);
            assert_eq!(config.options.language, Language::Locale(locale.into()));
            assert!(!config.options.auto_listen);
            assert_eq!(std::fs::read(&path).unwrap(), original);
            config.save(&path).unwrap();
            let saved: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            assert_eq!(
                saved["options"]["language"],
                serde_json::json!({ "locale": locale })
            );
        }
    }
}

#[test]
fn language_selection_rejects_aliases_and_unknown_identifiers() {
    for name in ["", "de", "zh-cn", "ZH_cn", " en ", "chinese", "english"] {
        assert_eq!(Language::from_name(name), None, "{name}");
    }
    for serialized in [r#""chinese""#, r#""english""#] {
        assert!(serde_json::from_str::<Language>(serialized).is_err());
    }
}

#[test]
fn unsupported_schema_and_unknown_function_are_rejected_without_writing() {
    let dir = tempfile::tempdir().unwrap();
    let unsupported_schema = dir.path().join("unsupported-schema.json");
    let mut invalid = serde_json::to_value(Config::default()).unwrap();
    invalid["schema"] = serde_json::json!(5);
    let invalid_bytes = serde_json::to_vec(&invalid).unwrap();
    std::fs::write(&unsupported_schema, &invalid_bytes).unwrap();
    assert!(Config::load(&unsupported_schema).is_err());
    assert_eq!(std::fs::read(&unsupported_schema).unwrap(), invalid_bytes);

    let unknown = dir.path().join("unknown-function.json");
    let mut invalid = serde_json::to_value(Config::default()).unwrap();
    invalid["functions"] = serde_json::json!({
        "media.not-a-function": {
            "enabled": true,
            "shortcuts": []
        }
    });
    let invalid_bytes = serde_json::to_vec(&invalid).unwrap();
    std::fs::write(&unknown, &invalid_bytes).unwrap();
    assert!(Config::load(&unknown).is_err());
    assert_eq!(std::fs::read(&unknown).unwrap(), invalid_bytes);
}
#[test]
fn legacy_config_only_gains_the_app_function_and_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut original = Config::default();
    original
        .functions
        .get_mut(&taprelay_core::function::FunctionId::MediaMute)
        .unwrap()
        .enabled = true;
    let mut json = serde_json::to_value(&original).unwrap();
    json["functions"]
        .as_object_mut()
        .unwrap()
        .remove("app.toggle-listening");
    let bytes = serde_json::to_vec(&json).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let loaded = Config::load(&path).unwrap();
    assert_eq!(loaded.functions, original.functions);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    loaded.save(&path).unwrap();
    assert_eq!(Config::load(&path).unwrap().functions, original.functions);
    json["functions"]
        .as_object_mut()
        .unwrap()
        .remove("media.mute");
    std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
    assert!(Config::load(&path).is_err());
}

#[test]
fn typed_foreground_identity_keeps_windows_config_bytes_unchanged() {
    use taprelay_core::foreground_app::ForegroundAppGroup;
    let original = r#"{"name":"Games","foreground_apps":["C:\\Apps\\GAME.EXE"]}"#;
    let group: ForegroundAppGroup = serde_json::from_str(original).unwrap();
    assert_eq!(serde_json::to_string(&group).unwrap(), original);
}
