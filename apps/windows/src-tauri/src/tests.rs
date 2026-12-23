// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use super::*;

#[cfg(test)]
mod session_tests {
    use super::*;

    #[test]
    fn visual_target_ignores_references_in_user_text() {
        assert_eq!(extract_element_index("type #31 \"hola\""), Some(31));
        assert_eq!(extract_element_index("type \"orden #42 de hoy\""), None);
        assert_eq!(extract_element_index("say \"pulsa #3 ahora\""), None);
        assert_eq!(extract_click_point("click -120 50 right"), Some((-120, 50)));
        assert_eq!(extract_click_point("press #1"), None);
    }

    #[test]
    fn command_bar_height_stays_compact_for_every_state() {
        for width in [0, 390, 480, 560, u32::MAX] {
            for listening in [false, true] {
                for bubble in [false, true] {
                    let (w, h) = command_bar_size(width, listening, bubble);
                    assert!(h <= 56 && w <= 560);
                }
            }
        }
    }

    #[test]
    fn tray_toggle_collapses_bar_and_restores_bubble_or_hidden_bar() {
        assert!(should_collapse_bar(true, false));
        assert!(!should_collapse_bar(true, true));
        assert!(!should_collapse_bar(false, false));
        assert!(!should_collapse_bar(false, true));
    }

    #[test]
    fn tray_actions_open_the_expected_windows() {
        assert_eq!(tray_window_label("show"), Some("main"));
        assert_eq!(tray_window_label("command"), Some("command-bar"));
        assert_eq!(tray_window_label("unknown"), None);
    }

    #[test]
    fn app_icon_uses_real_bundled_brand_png() {
        let (rgba, width, height) = app_icon_rgba();
        assert_eq!(width, 128);
        assert_eq!(height, 128);
        assert_eq!(rgba.len(), 128 * 128 * 4);
        // Must contain the AresDive red emblem, not the old blue placeholder square.
        assert!(rgba.chunks_exact(4).any(|px| px[0] > 160 && px[1] < 80 && px[2] < 80 && px[3] > 200));
        assert!(!rgba.chunks_exact(4).any(|px| px == [31, 98, 220, 255]));
    }

    #[test]
    fn confirmation_is_bound_to_the_current_request_and_single_use() {
        let mut pending = Some("current".to_string());
        assert!(confirmation_reply(&mut pending, "stale", true).is_none());
        assert_eq!(pending.as_deref(), Some("current"));
        let reply = confirmation_reply(&mut pending, "current", true).unwrap();
        assert_eq!(reply["request_id"], "current");
        assert_eq!(reply["accepted"], true);
        assert!(confirmation_reply(&mut pending, "current", true).is_none());
    }

    #[test]
    fn commands_must_match_the_active_target_and_observation() {
        let mut command =
            json!({"target":{"device":"local-win", "app":null, "window":null}, "frame_epoch":0});
        assert!(matches_task_target(&command, "local-win", 0));
        command["frame_epoch"] = json!(1);
        assert!(!matches_task_target(&command, "local-win", 0));
        command["frame_epoch"] = json!(0);
        command["target"]["window"] = json!("otro");
        assert!(!matches_task_target(&command, "local-win", 0));
        command["target"]["window"] = Value::Null;
        command["target"]["device"] = json!("otro");
        assert!(!matches_task_target(&command, "local-win", 0));
    }
    #[test]
    fn confirmation_matches_exact_command_and_is_not_transferable() {
        let target = json!({"device":"local-win", "app":null, "window":null});
        let approved = json!({"task":"t1", "target":target, "action":"click 1 2"});
        let mut command = json!({"task":"t1", "target":approved["target"], "line":"click 1 2"});
        assert!(matches_approval(&command, &approved));
        command["line"] = json!("click 1 3");
        assert!(!matches_approval(&command, &approved));
        command["line"] = json!("click 1 2");
        command["task"] = json!("other");
        assert!(!matches_approval(&command, &approved));
        assert!(is_informational("done \"ok\""));
        assert!(!is_informational("click 1 2"));
        assert!(!is_informational("run_program x"));
        assert!(is_drive_allowed("list_windows"));
        assert!(is_drive_allowed(r#"find_app "calc""#));
        assert!(is_drive_allowed(r#"focus_window "navegador""#));
        assert!(is_drive_allowed(r#"find_files "cv""#));
        assert!(is_drive_allowed(r#"read_file "f1""#));
        assert!(is_drive_allowed(r#"remember "prefiero español""#));
        assert!(is_drive_allowed(r#"forget "español""#));
        assert!(!is_drive_allowed(r#"read_file "1""#));
        assert!(!is_drive_allowed(r#"read_file "C:\\Windows\\win.ini""#));
    }
    #[test]
    fn envelopes_are_versioned_and_distinct() {
        let first = envelope("hello");
        let second = envelope("hello");
        assert_eq!(first["v"], 1);
        assert_ne!(first["id"], second["id"]);
    }

    #[test]
    fn pointer_layer_capability_has_no_command_permissions() {
        let raw = include_str!("../capabilities/pointer-layer.json");
        let parsed: Value = serde_json::from_str(raw).expect("capability JSON válido");
        let perms = parsed["permissions"].as_array().expect("lista permissions");
        for perm in perms {
            let s = perm.as_str().unwrap_or_default();
            assert!(
                !s.starts_with("allow-"),
                "la capa visual no debe tener comandos de la app: {s}"
            );
        }
    }

    #[test]
    fn notice_capability_only_allows_notice_commands() {
        let parsed: Value = serde_json::from_str(include_str!("../capabilities/notice.json")).unwrap();
        let commands: Vec<_> = parsed["permissions"].as_array().unwrap().iter()
            .filter_map(Value::as_str).filter(|s| s.starts_with("allow-")).collect();
        assert_eq!(commands, ["allow-notice-ready", "allow-notice-action"]);
    }

    #[test]
    fn actions_capability_is_limited_to_the_bridge() {
        let parsed: Value = serde_json::from_str(include_str!("../capabilities/actions.json")).unwrap();
        let commands: Vec<_> = parsed["permissions"].as_array().unwrap().iter()
            .filter_map(Value::as_str).filter(|s| s.starts_with("allow-")).collect();
        assert_eq!(commands, ["allow-actions-ready", "allow-actions-request", "allow-actions-resize"]);
    }

    #[test]
    fn phase_hub_maps_all_lifecycle_events() {
        assert_eq!(
            phase_for_event(&json!({"type":"state","state":"thinking"})).map(|v| v.0),
            Some("interpreting")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"state","state":"listening"})).map(|v| v.0),
            Some("listening")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"command","line":"say \"hola\""})).map(|v| v.0),
            Some("proposing")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"confirm_request"})).map(|v| v.0),
            Some("awaiting_confirmation")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"action-start"})).map(|v| v.0),
            Some("acting")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"action-result","ok":true})).map(|v| v.0),
            Some("verifying")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"state","state":"done"})).map(|v| v.0),
            Some("done")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"stopped"})).map(|v| v.0),
            Some("stopped")
        );
        assert_eq!(
            phase_for_event(&json!({"type":"client_error","message":"x"})).map(|v| v.0),
            Some("error")
        );
    }
}

#[test]
fn desktop_keys() {
    let mut p = settings::Preferences::default();
    assert_eq!(parse_keys(&p).unwrap().len(), 7);
    p.bar_key = p.talk_key.clone();
    assert!(parse_keys(&p).is_err());
}
#[test]
fn desktop_tray_graph_dimensions() {
    let rgba = tray_graph_rgba(&[10.0, 45.0, 75.0, 95.0]);
    assert_eq!(rgba.len(), 16 * 16 * 4);
}
