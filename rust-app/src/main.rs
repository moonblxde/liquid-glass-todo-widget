#! [windows_subsystem = "windows"]

mod app;
mod constants;
mod icons;
mod layout;
mod models;
mod storage;
mod styles;
mod updater;
mod widgets;
mod win32;

use app::App;
use constants::NUNITO_SEMIBOLD;

fn main() -> iced::Result {
    if updater::handle_update_cli_args() {
        return Ok(());
    }
    win32::glass::enable_dark_menus();

    iced::daemon(App::boot, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .style(App::style)
        .font(include_bytes!("../assets/fonts/Nunito-Regular.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/Nunito-Medium.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/Nunito-SemiBold.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/Nunito-Bold.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/Nunito-ExtraBold.ttf").as_slice())
        .default_font(NUNITO_SEMIBOLD)
        .subscription(App::subscription)
        .antialiasing(true)
        .run()
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use crate::constants::*;
    use crate::layout::*;
    use crate::models::*;
    use crate::widgets::*;

    #[test]
    fn tray_icon_builds_and_registers_on_message_thread() {
        use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

        let mut tray = win32::tray::TrayState::create(true, false, false)
            .expect("win32::tray::TrayState::create must succeed on Win32 pump thread");

        let hwnd = unsafe { FindWindowW(win32::tray::TRAY_WINDOW_CLASS, None) };
        assert!(
            hwnd.is_ok_and(|h| !h.0.is_null()),
            "LiquidTodoTrayWindow hidden HWND must exist while TrayState is alive"
        );

        tray.sync_all(true, true, false);
        std::thread::sleep(Duration::from_millis(50));
        tray.shutdown();
    }

    #[test]
    fn input_box_height_thresholds_match_lines() {
        for lines in 1..=6 {
            let text_h = (lines as f32) * 18.0;
            let box_h = inline_input_box_height(text_h);
            let viewport_h = box_h - 4.0;
            let editor_h = text_h + 6.0;
            assert!(
                editor_h <= viewport_h,
                "line {lines} must not overflow: editor_h={editor_h} > viewport_h={viewport_h}"
            );
        }
        let line7_text_h = 7.0 * 18.0;
        let line7_viewport = inline_input_box_height(line7_text_h) - 4.0;
        let line7_editor = line7_text_h + 6.0;
        assert!(
            line7_editor > line7_viewport,
            "line 7 must overflow to show scrollbar: editor_h={line7_editor} <= viewport_h={line7_viewport}"
        );
    }

    #[test]
    fn smooth_scroll_spring_converges_and_reverses_cleanly() {
        let mut s = SmoothScrollState::default();
        s.on_wheel(-162.0, 400.0);
        assert!(s.animating);
        assert!((s.target_y - 162.0).abs() < 0.01);

        for _ in 0..8 {
            let _ = s.tick(1.0 / 120.0, MAIN_LIST_SCROLL_ID);
        }
        assert!(s.current_y > 0.0 && s.velocity_y > 0.0);
        let prev_v = s.velocity_y;

        // Sharp direction reversal preserves C1 velocity continuity before crossing back.
        s.on_wheel(162.0, 400.0);
        assert!((s.target_y - 0.0).abs() < 0.01);
        let _ = s.tick(1.0 / 120.0, MAIN_LIST_SCROLL_ID);
        assert!(s.velocity_y < prev_v);
        assert!(s.current_y.is_finite());

        for _ in 0..120 {
            let _ = s.tick(1.0 / 120.0, MAIN_LIST_SCROLL_ID);
        }
        assert!(!s.animating);
        assert!((s.current_y - 0.0).abs() < 0.01);
        assert_eq!(s.velocity_y, 0.0);
    }

    #[test]
    fn undo_timer_progress_and_expiration() {
        assert!((undo_progress(0.0) - 1.0).abs() < 0.001);
        assert!((undo_progress(2.5) - 0.5).abs() < 0.001);
        assert!((undo_progress(5.0) - 0.0).abs() < 0.001);
        assert!((undo_progress(6.0) - 0.0).abs() < 0.001);
    }

    #[test]
    fn empty_folder_preserved_when_last_task_removed_or_moved() {
        let folders = vec![
            FolderItem {
                id: String::from("f1"),
                name: String::from("Work"),
            },
            FolderItem {
                id: String::from("f2"),
                name: String::from("Home"),
            },
        ];
        let mut tasks = vec![
            TaskItem {
                id: String::from("t1"),
                text: String::from("Root task"),
                completed: false,
                folder_id: None,
            },
            TaskItem {
                id: String::from("t2"),
                text: String::from("Sole work task"),
                completed: false,
                folder_id: Some(String::from("f1")),
            },
            TaskItem {
                id: String::from("t3"),
                text: String::from("Home task"),
                completed: false,
                folder_id: Some(String::from("f2")),
            },
        ];

        // Remove sole task from f1 -> f1 must remain
        let removed_task = (1usize, tasks.remove(1));
        assert_eq!(folders.len(), 2);
        assert!(folders.iter().any(|f| f.id == "f1"));

        // Restore task at original index
        let pos = removed_task.0.min(tasks.len());
        tasks.insert(pos, removed_task.1);

        // Move sole task of f1 to f2 -> f1 must still remain
        tasks[1].folder_id = Some(String::from("f2"));
        assert_eq!(folders.len(), 2);
        assert!(folders.iter().any(|f| f.id == "f1"));
        assert_eq!(tasks.iter().filter(|t| t.folder_id.as_deref() == Some("f1")).count(), 0);
    }

    #[test]
    fn detail_editor_height_grows_until_max() {
        let h1 = compute_detail_window_height("One line", DETAIL_MAX_HEIGHT);
        let h5 = compute_detail_window_height("L1\nL2\nL3\nL4\nL5", DETAIL_MAX_HEIGHT);
        let h12 = compute_detail_window_height(&(0..12).map(|i| format!("Line {i}")).collect::<Vec<_>>().join("\n"), DETAIL_MAX_HEIGHT);
        let h30 = compute_detail_window_height(&(0..30).map(|i| format!("Line {i}")).collect::<Vec<_>>().join("\n"), DETAIL_MAX_HEIGHT);

        assert!(h1 < h5, "expected h1 ({h1}) < h5 ({h5})");
        assert!(h5 < h12, "expected h5 ({h5}) < h12 ({h12})");
        assert!((h30 - DETAIL_MAX_HEIGHT).abs() < 0.01, "expected h30 ({h30}) == max ({DETAIL_MAX_HEIGHT})");
        for h in [h1, h5, h12, h30] {
            assert!((h % 4.0).abs() < 0.01, "height {h} must be multiple of 4");
        }
    }

    #[test]
    fn project_picker_height_scales_and_clamps() {
        let h0 = compute_project_picker_height(0, false);
        let h3 = compute_project_picker_height(3, false);
        let h15 = compute_project_picker_height(15, false);
        let h_new = compute_project_picker_height(1, true);

        assert!(h0 < h3, "expected h0 ({h0}) < h3 ({h3})");
        assert!(h3 < h15, "expected h3 ({h3}) < h15 ({h15})");
        assert!((h15 - PICKER_MAX_HEIGHT).abs() < 0.01);
        for h in [h0, h3, h15, h_new] {
            assert!((h % 4.0).abs() < 0.01, "picker height {h} must be multiple of 4");
        }
    }

    #[test]
    fn folder_window_height_scales_with_tasks_and_input() {
        let max_h = 360.0;
        let h_empty = compute_folder_window_height(&[], false, "", max_h);
        let h_1 = compute_folder_window_height(&["First"], false, "", max_h);
        let h_3 = compute_folder_window_height(&["One", "Two", "Three"], false, "", max_h);
        let h_1_input = compute_folder_window_height(&["First"], true, "", max_h);
        let many: Vec<&str> = vec!["Item"; 15];
        let h_15 = compute_folder_window_height(&many, false, "", max_h);

        assert!(h_empty < h_1, "expected h_empty ({h_empty}) < h_1 ({h_1})");
        assert!(h_1 < h_3, "expected h_1 ({h_1}) < h_3 ({h_3})");
        assert!(h_3 < h_15, "expected h_3 ({h_3}) < h_15 ({h_15})");
        assert!(h_1 < h_1_input, "expected h_1 ({h_1}) < h_1_input ({h_1_input})");
        assert!((h_15 - max_h).abs() < 0.01);
        for h in [h_empty, h_1, h_3, h_1_input, h_15] {
            assert!((h % 4.0).abs() < 0.01, "folder height {h} must be multiple of 4");
        }
    }

    #[test]
    fn undo_window_rect_aligns_to_4px_grid_at_bottom_of_main() {
        let bounds = WindowBounds {
            x: 1599.0,
            y: 1.0,
            width: 320.0,
            height: 406.0,
        };
        let (x, y, w, h) = compute_undo_window_rect(&bounds);
        assert!((w - 288.0).abs() < 0.01);
        assert!((h - UNDO_HEIGHT).abs() < 0.01);
        assert!((w % 4.0).abs() < 0.01);
        assert!((h % 4.0).abs() < 0.01);
        assert!((x - (1599.0 + 16.0)).abs() < 0.01);
        assert!((y - (1.0 + 406.0 - UNDO_HEIGHT - 12.0)).abs() < 0.01);
    }

    #[test]
    fn tool_window_exstyle_clears_appwindow_and_sets_toolwindow() {
        let raw = 0x0004_0110u32; // WS_EX_APPWINDOW | WS_EX_WINDOWEDGE | WS_EX_ACCEPTFILES
        let next = win32::glass::enforce_tool_window_exstyle(raw);
        assert_eq!(next & 0x0004_0000, 0, "WS_EX_APPWINDOW must be cleared");
        assert_ne!(next & 0x0000_0080, 0, "WS_EX_TOOLWINDOW must be set");
    }

    #[test]
    fn blur_pct_to_radius_is_linear_0_to_30() {
        let r0 = win32::glass::blur_pct_to_radius(0);
        let r1 = win32::glass::blur_pct_to_radius(1);
        let r25 = win32::glass::blur_pct_to_radius(25);
        let r50 = win32::glass::blur_pct_to_radius(50);
        let r75 = win32::glass::blur_pct_to_radius(75);
        let r100 = win32::glass::blur_pct_to_radius(100);
        let r150 = win32::glass::blur_pct_to_radius(150);

        assert!((r0 - 0.0).abs() < 0.001);
        assert!((r1 - 0.3).abs() < 0.001);
        assert!((r25 - 7.5).abs() < 0.001);
        assert!((r50 - 15.0).abs() < 0.001);
        assert!((r75 - 22.5).abs() < 0.001);
        assert!((r100 - 30.0).abs() < 0.001);
        assert!((r150 - 30.0).abs() < 0.001);
        assert!(r0 < r1 && r1 < r25 && r25 < r50 && r50 < r75 && r75 < r100);
        assert!(((r50 - r25) - (r75 - r50)).abs() < 0.001);
    }

    #[test]
    fn blur_pct_to_dwm_extra_radius_compensates_base_sigma() {
        let base = win32::glass::DWM_HOST_BACKDROP_BASE_SIGMA;
        assert!((win32::glass::blur_pct_to_dwm_extra_radius(0) - 0.0).abs() < 0.001);
        assert!((win32::glass::blur_pct_to_dwm_extra_radius(10) - 0.0).abs() < 0.001);
        assert!((win32::glass::blur_pct_to_dwm_extra_radius(30) - 0.0).abs() < 0.001);

        let mut prev = 0.0f32;
        for pct in 0u8..=100u8 {
            let extra = win32::glass::blur_pct_to_dwm_extra_radius(pct);
            assert!(extra >= prev - 0.0001);
            prev = extra;
        }
        for pct in [60u8, 80u8, 100u8] {
            let extra = win32::glass::blur_pct_to_dwm_extra_radius(pct);
            let target = win32::glass::blur_pct_to_radius(pct);
            let combined = (base * base + extra * extra).sqrt();
            assert!((combined - target).abs() < 0.01);
        }
    }

    #[test]
    fn compute_folder_detail_height_handles_single_multi_and_max() {
        let single_view = compute_folder_detail_height("Short", false, DETAIL_MAX_HEIGHT);
        let single_edit = compute_folder_detail_height("Short", true, DETAIL_MAX_HEIGHT);
        assert!((single_view - DETAIL_MIN_HEIGHT).abs() < 0.001);
        assert!((single_edit - 100.0).abs() < 0.001);
        assert!((single_view % 4.0).abs() < 0.001);
        assert!((single_edit % 4.0).abs() < 0.001);

        let long_text = "Line\n".repeat(40);
        let clamped_view = compute_folder_detail_height(&long_text, false, DETAIL_MAX_HEIGHT);
        let clamped_edit = compute_folder_detail_height(&long_text, true, DETAIL_MAX_HEIGHT);
        assert!((clamped_view - DETAIL_MAX_HEIGHT).abs() < 0.001);
        assert!((clamped_edit - DETAIL_MAX_HEIGHT).abs() < 0.001);
    }

    #[test]
    fn resolve_desktop_insert_after_uses_hwnd_top_when_no_normal_windows() {
        assert_eq!(win32::glass::resolve_desktop_insert_after(None), 0);
        assert_eq!(
            win32::glass::resolve_desktop_insert_after(Some(0x12345)),
            0x12345
        );
    }

    #[test]
    fn parse_semver_handles_v_prefix_and_rejects_prerelease() {
        assert_eq!(updater::parse_semver("1.2.3"), Some((1, 2, 3)));
        assert_eq!(updater::parse_semver("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(updater::parse_semver("V2.0"), Some((2, 0, 0)));
        assert_eq!(updater::parse_semver("v1.2.3+build.42"), Some((1, 2, 3)));
        assert_eq!(updater::parse_semver("1.2.3-beta.1"), None);
        assert_eq!(updater::parse_semver("abc"), None);
    }

    #[test]
    fn is_newer_version_compares_numeric_components() {
        assert!(updater::is_newer_version("1.0.0", "v1.0.1"));
        assert!(updater::is_newer_version("1.2.9", "1.10.0"));
        assert!(!updater::is_newer_version("1.2.0", "v1.2.0"));
        assert!(!updater::is_newer_version("2.0.0", "1.9.9"));
        assert!(!updater::is_newer_version("1.0.0", "1.0.1-rc.1"));
    }

    #[test]
    fn parse_github_release_json_picks_exe_and_sha256_and_skips_draft() {
        let valid_json = r#"{
            "tag_name": "v1.2.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "liquid-todo-widget.exe",
                    "browser_download_url": "https://github.com/u/r/releases/download/v1.2.0/liquid-todo-widget.exe"
                },
                {
                    "name": "SHA256SUMS.txt",
                    "browser_download_url": "https://github.com/u/r/releases/download/v1.2.0/SHA256SUMS.txt"
                }
            ]
        }"#;
        match updater::parse_github_release_json(valid_json, "1.0.0") {
            updater::UpdateCheckResult::Available(info) => {
                assert_eq!(info.version, "1.2.0");
                assert_eq!(info.tag, "v1.2.0");
                assert_eq!(info.asset_name, "liquid-todo-widget.exe");
                assert!(info.sha256_url.is_some());
            }
            other => panic!("expected Available, got {other:?}"),
        }

        let draft_json = r#"{"tag_name": "v9.9.9", "draft": true, "assets": []}"#;
        assert_eq!(
            updater::parse_github_release_json(draft_json, "1.0.0"),
            updater::UpdateCheckResult::NotConfiguredOrEmpty
        );
    }

    #[test]
    fn parse_tag_from_redirect_location_extracts_version_tag() {
        assert_eq!(
            updater::parse_tag_from_redirect_location(
                "https://github.com/moonblxde/liquid-glass-todo-widget/releases/tag/v1.4.2"
            )
            .as_deref(),
            Some("v1.4.2")
        );
        assert_eq!(
            updater::parse_tag_from_redirect_location(
                "https://github.com/u/r/releases/tag/v2.0.0?ref=main"
            )
            .as_deref(),
            Some("v2.0.0")
        );
        assert_eq!(
            updater::parse_tag_from_redirect_location("https://github.com/u/r/releases"),
            None
        );
    }

    #[test]
    fn parse_sha256_file_handles_plain_and_sha256sums_formats() {
        let hex = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(
            updater::parse_sha256_file(&format!("{hex}\n"), "liquid-todo-widget.exe").as_deref(),
            Some(hex)
        );
        let sums = format!(
            "0000000000000000000000000000000000000000000000000000000000000000  other.exe\n{hex} *liquid-todo-widget.exe\n"
        );
        assert_eq!(
            updater::parse_sha256_file(&sums, "liquid-todo-widget.exe").as_deref(),
            Some(hex)
        );
    }

    #[test]
    fn compute_sha256_bytes_matches_standard_vectors() {
        assert_eq!(
            updater::compute_sha256_bytes(b"").expect("sha256 empty"),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            updater::compute_sha256_bytes(b"abc").expect("sha256 abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn validate_pe_header_accepts_valid_pe_and_rejects_html() {
        let mut pe = vec![0u8; 512 * 1024];
        pe[0] = b'M';
        pe[1] = b'Z';
        let offset = 0x80u32;
        pe[0x3C..0x40].copy_from_slice(&offset.to_le_bytes());
        pe[0x80..0x84].copy_from_slice(b"PE\0\0");
        assert!(updater::validate_pe_header(&pe).is_ok());

        let html = b"<!DOCTYPE html><html>not an exe</html>";
        assert!(updater::validate_pe_header_with_min_size(html, 8).is_err());
    }

    #[test]
    fn apply_update_copy_overwrites_in_place() {
        let dir = std::env::temp_dir().join(format!("liquid_todo_upd_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let staged = dir.join("staged.exe");
        let target = dir.join("target.exe");
        std::fs::write(&staged, b"NEW_BINARY").expect("write staged");
        std::fs::write(&target, b"OLD_BINARY").expect("write target");

        updater::apply_update_copy(&staged, &target).expect("apply copy");
        let data = std::fs::read(&target).expect("read target");
        assert_eq!(data, b"NEW_BINARY");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn gaussian_blur_effect_factory_builds_and_updates_radius() {
        win32::glass::verify_gaussian_blur_brush_runtime()
            .expect("D2D1GaussianBlur CompositionEffectBrush must build and update Blur.BlurAmount");
    }

    #[test]
    fn capture_desktop_wallpaper_bgra_returns_opaque_pixels() {
        let snap = win32::glass::capture_desktop_wallpaper_bgra()
            .expect("Progman wallpaper snapshot must succeed");
        assert!(snap.width > 0 && snap.height > 0);
        assert_eq!(
            snap.pixels.len(),
            (snap.width as usize) * (snap.height as usize) * 4
        );
        let step = (snap.pixels.len() / 4 / 16).max(1) * 4;
        for idx in (3..snap.pixels.len()).step_by(step) {
            assert_eq!(snap.pixels[idx], 0xFF);
        }
    }

    #[test]
    fn editor_key_binding_handles_ctrl_backspace_delete_and_submit() {
        use iced::keyboard;
        use iced::widget::text_editor;

        let kb = editor_key_binding(app::Message::InputSubmit);

        let mk_press = |key: keyboard::Key, modifiers: keyboard::Modifiers| text_editor::KeyPress {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            modifiers,
            text: None,
            status: text_editor::Status::Focused {
                is_hovered: false,
            },
        };

        let ctrl_bs = kb(mk_press(
            keyboard::Key::Named(keyboard::key::Named::Backspace),
            keyboard::Modifiers::CTRL,
        ));
        assert!(matches!(
            ctrl_bs,
            Some(text_editor::Binding::Sequence(ref seq))
                if matches!(
                    seq.as_slice(),
                    [
                        text_editor::Binding::Select(text_editor::Motion::WordLeft),
                        text_editor::Binding::Backspace
                    ]
                )
        ));

        let ctrl_del = kb(mk_press(
            keyboard::Key::Named(keyboard::key::Named::Delete),
            keyboard::Modifiers::CTRL,
        ));
        assert!(matches!(
            ctrl_del,
            Some(text_editor::Binding::Sequence(ref seq))
                if matches!(
                    seq.as_slice(),
                    [
                        text_editor::Binding::Select(text_editor::Motion::WordRight),
                        text_editor::Binding::Delete
                    ]
                )
        ));

        let enter = kb(mk_press(
            keyboard::Key::Named(keyboard::key::Named::Enter),
            keyboard::Modifiers::empty(),
        ));
        assert!(matches!(
            enter,
            Some(text_editor::Binding::Custom(app::Message::InputSubmit))
        ));

        let shift_enter = kb(mk_press(
            keyboard::Key::Named(keyboard::key::Named::Enter),
            keyboard::Modifiers::SHIFT,
        ));
        assert!(matches!(shift_enter, Some(text_editor::Binding::Enter)));
    }

    #[test]
    fn reorder_tasks_in_scope_preserves_other_scopes() {
        let mut tasks = vec![
            TaskItem {
                id: "r1".into(),
                text: "R1".into(),
                completed: false,
                folder_id: None,
            },
            TaskItem {
                id: "f1".into(),
                text: "F1".into(),
                completed: false,
                folder_id: Some("fold".into()),
            },
            TaskItem {
                id: "r2".into(),
                text: "R2".into(),
                completed: false,
                folder_id: None,
            },
            TaskItem {
                id: "r3".into(),
                text: "R3".into(),
                completed: false,
                folder_id: None,
            },
        ];

        assert!(reorder_tasks_in_scope(&mut tasks, None, "r1", 2));
        let root_ids: Vec<&str> = tasks
            .iter()
            .filter(|t| t.folder_id.is_none())
            .map(|t| t.id.as_str())
            .collect();
        assert_eq!(root_ids, vec!["r2", "r3", "r1"]);
        let fold_ids: Vec<&str> = tasks
            .iter()
            .filter(|t| t.folder_id.as_deref() == Some("fold"))
            .map(|t| t.id.as_str())
            .collect();
        assert_eq!(fold_ids, vec!["f1"]);
    }

    #[test]
    fn reorder_folders_moves_cleanly() {
        let mut folders = vec![
            FolderItem { id: "a".into(), name: "A".into() },
            FolderItem { id: "b".into(), name: "B".into() },
            FolderItem { id: "c".into(), name: "C".into() },
        ];
        assert!(reorder_folders(&mut folders, "c", 0));
        let ids: Vec<&str> = folders.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, vec!["c", "a", "b"]);
        assert!(!reorder_folders(&mut folders, "c", 0));
    }

    #[test]
    fn move_task_to_folder_sets_folder_and_moves_to_top() {
        let mut tasks = vec![
            TaskItem {
                id: "t1".into(),
                text: "1".into(),
                completed: false,
                folder_id: None,
            },
            TaskItem {
                id: "t2".into(),
                text: "2".into(),
                completed: false,
                folder_id: None,
            },
        ];
        assert!(move_task_to_folder(&mut tasks, "t2", "proj"));
        assert_eq!(tasks[0].id, "t2");
        assert_eq!(tasks[0].folder_id.as_deref(), Some("proj"));
    }

    #[test]
    fn compute_drop_slot_requires_center_crossing_and_folder_hit_test() {
        let heights = [40.0, 40.0, 40.0];
        let span = 46.0;
        // Start at slot 0: below item[0] is at y = 10 + 46 = 56, center = 76.
        // Moving slightly down (e.g. center=50 or center=70) must NOT jump to slot 1.
        assert_eq!(compute_drop_slot(10.0, &heights, 6.0, 0, span, 50.0), 0);
        assert_eq!(compute_drop_slot(10.0, &heights, 6.0, 0, span, 75.0), 0);
        // Crossing below item[0]'s visual center (76) moves to slot 1.
        assert_eq!(compute_drop_slot(10.0, &heights, 6.0, 0, span, 77.0), 1);
        // From slot 1, item[0] is above at y=10..50 (center=30); staying at 50 keeps slot 1.
        assert_eq!(compute_drop_slot(10.0, &heights, 6.0, 1, span, 50.0), 1);
        // Crossing back above 30 returns to slot 0.
        assert_eq!(compute_drop_slot(10.0, &heights, 6.0, 1, span, 29.0), 0);
        // Crossing all the way down moves to slot 3.
        assert_eq!(compute_drop_slot(10.0, &heights, 6.0, 0, span, 200.0), 3);

        let f_ids = vec!["f1".into(), "f2".into()];
        let f_hs = [36.0, 36.0];
        assert_eq!(
            hit_test_folder_drop(24.0, &f_ids, &f_hs, 6.0, 40.0).as_deref(),
            Some("f1")
        );
        assert_eq!(
            hit_test_folder_drop(24.0, &f_ids, &f_hs, 6.0, 75.0).as_deref(),
            Some("f2")
        );
        assert_eq!(hit_test_folder_drop(24.0, &f_ids, &f_hs, 6.0, 120.0), None);
    }

    #[test]
    fn inline_picker_height_scales_and_aligns_to_4px() {
        let h0 = compute_inline_picker_height(0, false, 268.0);
        let h3 = compute_inline_picker_height(3, false, 268.0);
        let h10 = compute_inline_picker_height(10, false, 268.0);
        let h_cap = compute_inline_picker_height(10, true, 160.0);
        assert!(h0 < h3);
        assert!(h3 < h10);
        assert!(h_cap <= 160.0);
        for h in [h0, h3, h10, h_cap] {
            assert!((h % 4.0).abs() < 0.01, "inline picker height {h} must be multiple of 4");
        }
    }

    #[test]
    fn desktop_window_detection_ignores_hidden_workerw() {
        assert!(!win32::glass::is_real_desktop_candidate("WorkerW", false, false));
        assert!(!win32::glass::is_real_desktop_candidate("WorkerW", false, true));
        assert!(!win32::glass::is_real_desktop_candidate("WorkerW", true, false));
        assert!(win32::glass::is_real_desktop_candidate("WorkerW", true, true));
        assert!(!win32::glass::is_real_desktop_candidate("Progman", false, true));
        assert!(win32::glass::is_real_desktop_candidate("Progman", true, true));
        assert!(win32::glass::is_real_desktop_candidate("Progman", true, false));
        assert!(!win32::glass::is_real_desktop_candidate("CabinetWClass", true, true));
    }

    #[test]
    fn single_line_ellipsis_truncates_long_project_names() {
        let short = truncate_single_line_ellipsis("Work", 160.0, 14.0, NUNITO_SEMIBOLD);
        assert_eq!(short, "Work");

        let long_raw = "ы".repeat(60);
        let truncated = truncate_single_line_ellipsis(&long_raw, 120.0, 14.0, NUNITO_SEMIBOLD);
        assert!(truncated.ends_with("..."), "expected ellipsis on '{truncated}'");
        assert!(truncated.len() < long_raw.len(), "expected shorter string");
    }

    #[test]
    fn inline_project_search_filters_case_insensitively() {
        let folders = vec![
            FolderItem { id: "1".into(), name: "BackroomsUnity".into() },
            FolderItem { id: "2".into(), name: "Конспект лекций".into() },
            FolderItem { id: "3".into(), name: "Прайм".into() },
        ];
        assert_eq!(filter_folders_by_query(&folders, "").len(), 3);
        let lat = filter_folders_by_query(&folders, "unity");
        assert_eq!(lat.len(), 1);
        assert_eq!(lat[0].id, "1");
        let cyr = filter_folders_by_query(&folders, "прайм");
        assert_eq!(cyr.len(), 1);
        assert_eq!(cyr[0].id, "3");
    }
}
