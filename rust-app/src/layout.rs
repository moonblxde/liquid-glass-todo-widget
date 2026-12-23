use iced::keyboard;
use iced::widget::text_editor;
use iced::{Font, Size};

use crate::app::Message;
use crate::constants::*;
use crate::models::*;

pub(crate) fn editor_key_binding(
    submit_message: Message,
) -> impl Fn(text_editor::KeyPress) -> Option<text_editor::Binding<Message>> {
    move |key_press| {
        if !matches!(key_press.status, text_editor::Status::Focused { .. }) {
            return None;
        }
        match key_press.key.as_ref() {
            keyboard::Key::Named(keyboard::key::Named::Enter) => {
                if key_press.modifiers.shift() {
                    Some(text_editor::Binding::Enter)
                } else {
                    Some(text_editor::Binding::Custom(submit_message.clone()))
                }
            }
            keyboard::Key::Named(keyboard::key::Named::Escape) => {
                Some(text_editor::Binding::Custom(Message::EscapePressed))
            }
            keyboard::Key::Named(keyboard::key::Named::Backspace)
                if key_press.modifiers.jump() =>
            {
                Some(text_editor::Binding::Sequence(vec![
                    text_editor::Binding::Select(text_editor::Motion::WordLeft),
                    text_editor::Binding::Backspace,
                ]))
            }
            keyboard::Key::Named(keyboard::key::Named::Delete)
                if key_press.modifiers.jump() =>
            {
                Some(text_editor::Binding::Sequence(vec![
                    text_editor::Binding::Select(text_editor::Motion::WordRight),
                    text_editor::Binding::Delete,
                ]))
            }
            _ => text_editor::Binding::from_key_press(key_press),
        }
    }
}


pub(crate) fn inline_input_box_height(text_h: f32) -> f32 {
    (((text_h + 12.0) / 4.0).ceil() * 4.0).clamp(32.0, 124.0)
}

pub(crate) fn measure_wrapped_text_height_lh(
    content: &str,
    width: f32,
    size: f32,
    line_height: iced::widget::text::LineHeight,
    font: Font,
) -> f32 {
    use iced::advanced::text::{Alignment as TextAlign, Paragraph as _, Text};
    let paragraph = <iced::Renderer as iced::advanced::text::Renderer>::Paragraph::with_text(Text {
        content,
        bounds: Size::new(width.max(40.0), f32::INFINITY),
        size: size.into(),
        line_height,
        font,
        align_x: TextAlign::Left,
        align_y: iced::alignment::Vertical::Top,
        shaping: iced::widget::text::Shaping::Auto,
        wrapping: iced::widget::text::Wrapping::WordOrGlyph,
    });
    paragraph.min_bounds().height
}

pub(crate) fn measure_wrapped_text_height(content: &str, width: f32, size: f32, font: Font) -> f32 {
    measure_wrapped_text_height_lh(
        content,
        width,
        size,
        iced::widget::text::LineHeight::default(),
        font,
    )
}


pub(crate) fn compute_undo_window_rect(bounds: &WindowBounds) -> (f32, f32, f32, f32) {
    let w = (((bounds.width - 32.0).max(200.0)) / 4.0).floor() * 4.0;
    let h = UNDO_HEIGHT;
    let x = bounds.x + ((bounds.width - w) * 0.5).round();
    let y = bounds.y + bounds.height - h - 12.0;
    (x, y, w, h)
}

pub(crate) fn compute_detail_window_height(content: &str, max_height: f32) -> f32 {
    let lh = iced::widget::text::LineHeight::Absolute(iced::Pixels(DETAIL_LINE_HEIGHT));
    let text_w = DETAIL_WIDTH - 48.0;
    let measured = measure_wrapped_text_height_lh(content, text_w, 14.0, lh, NUNITO_SEMIBOLD);
    let cap = max_height.max(DETAIL_MIN_HEIGHT);
    let raw = (measured + 70.0).clamp(DETAIL_MIN_HEIGHT, cap);
    let rounded = (raw / 4.0).ceil() * 4.0;
    rounded.min((cap / 4.0).floor() * 4.0).max(DETAIL_MIN_HEIGHT)
}

pub(crate) fn compute_folder_detail_height(content: &str, editing: bool, max_height: f32) -> f32 {
    let lh = iced::widget::text::LineHeight::Absolute(iced::Pixels(DETAIL_LINE_HEIGHT));
    let (text_w, overhead) = if editing {
        (DETAIL_WIDTH - 48.0, 80.0)
    } else {
        (DETAIL_WIDTH - 36.0, 68.0)
    };
    let measured = measure_wrapped_text_height_lh(content, text_w, 14.0, lh, NUNITO_SEMIBOLD);
    let cap = max_height.max(DETAIL_MIN_HEIGHT);
    let raw = (measured + overhead).clamp(DETAIL_MIN_HEIGHT, cap);
    let rounded = (raw / 4.0).ceil() * 4.0;
    rounded.min((cap / 4.0).floor() * 4.0).max(DETAIL_MIN_HEIGHT)
}

pub(crate) fn compute_inline_picker_height(
    filtered_count: usize,
    creating_new: bool,
    max_height: f32,
) -> f32 {
    let list_h = if filtered_count == 0 {
        26.0
    } else {
        ((filtered_count as f32) * 28.0 + ((filtered_count.saturating_sub(1)) as f32) * 2.0)
            .min(136.0)
    };
    let bottom_h = if creating_new { 30.0 } else { 28.0 };
    let raw = 16.0
        + 28.0
        + 4.0
        + list_h
        + 4.0
        + SEPARATOR_HEIGHT
        + 4.0
        + 28.0
        + 4.0
        + SEPARATOR_HEIGHT
        + 4.0
        + bottom_h;
    let cap = max_height.max(124.0).min(268.0);
    ((raw.clamp(124.0, cap)) / 4.0).ceil() * 4.0
}

pub(crate) fn compute_project_picker_height(folder_count: usize, creating_new: bool) -> f32 {
    let item_count = 1 + folder_count;
    let item_h = 28.0;
    let item_gap = 4.0;
    let list_h = (item_count as f32) * item_h
        + ((item_count.saturating_sub(1)) as f32) * item_gap
        + 4.0;
    let bottom_h = if creating_new { 30.0 } else { 28.0 };
    let raw = 16.0 + 16.0 + 18.0 + SEPARATOR_HEIGHT + list_h + bottom_h;
    ((raw.clamp(PICKER_MIN_HEIGHT, PICKER_MAX_HEIGHT)) / 4.0).ceil() * 4.0
}

pub(crate) fn compute_folder_window_height(
    task_texts: &[&str],
    input_open: bool,
    input_text: &str,
    max_height: f32,
) -> f32 {
    let line_h = iced::widget::text::LineHeight::default()
        .to_absolute(iced::Pixels(14.0))
        .0;
    let avail_w = (DETAIL_WIDTH - 20.0 - 16.0 - 24.0 - 22.0 - 8.0).max(60.0);
    let input_h = if input_open {
        let lh = iced::widget::text::LineHeight::Absolute(iced::Pixels(18.0));
        let th = measure_wrapped_text_height_lh(
            input_text,
            (DETAIL_WIDTH - 24.0 - 38.0 - 20.0).max(80.0),
            13.5,
            lh,
            NUNITO_SEMIBOLD,
        );
        inline_input_box_height(th) + 8.0
    } else {
        0.0
    };
    let list_h = if task_texts.is_empty() {
        32.0
    } else {
        let sum: f32 = task_texts
            .iter()
            .map(|t| {
                let raw_h = measure_wrapped_text_height(t, avail_w, 14.0, NUNITO_SEMIBOLD);
                let body_h = raw_h.clamp(22.0, line_h * 2.15);
                (body_h + 18.0).max(38.0)
            })
            .sum();
        sum + (task_texts.len().saturating_sub(1) as f32) * 6.0
    };
    let raw = 24.0 + 28.0 + 8.0 + input_h + list_h;
    let cap = max_height.max(FOLDER_MIN_HEIGHT);
    ((raw.clamp(FOLDER_MIN_HEIGHT, cap)) / 4.0).ceil() * 4.0
}

pub(crate) fn compute_quick_add_window_height(input_text: &str) -> f32 {
    let lh = iced::widget::text::LineHeight::Absolute(iced::Pixels(18.0));
    let avail_w = (QUICK_ADD_WIDTH - 24.0 - 38.0 - 26.0).max(80.0);
    let text_h = measure_wrapped_text_height_lh(input_text, avail_w, 13.5, lh, NUNITO_SEMIBOLD);
    let box_h = inline_input_box_height(text_h);
    let raw = 12.0 + box_h + 6.0 + 24.0 + 12.0;
    (raw / 4.0).ceil() * 4.0
}

pub(crate) fn compute_hotkeys_menu_height(item_count: usize, has_error: bool) -> f32 {
    let row_h = 28.0;
    let row_gap = 4.0;
    let list_h = if item_count == 0 {
        row_h
    } else {
        (item_count as f32) * row_h + (item_count.saturating_sub(1) as f32) * row_gap
    };
    let err_h = if has_error { 20.0 } else { 0.0 };
    let raw = 16.0 + 24.0 + 4.0 + (SEPARATOR_HEIGHT + 4.0) + 4.0 + list_h + err_h;
    let rounded = (raw.clamp(HOTKEYS_MIN_HEIGHT, HOTKEYS_MAX_HEIGHT) / 4.0).ceil() * 4.0;
    rounded.min(HOTKEYS_MAX_HEIGHT)
}

pub(crate) fn measure_cursor_y_range(
    content: &text_editor::Content,
    avail_w: f32,
    font_size: f32,
    line_height_px: f32,
    font: Font,
    top_padding: f32,
) -> (f32, f32) {
    let cursor = content.cursor().position;
    let lh = iced::widget::text::LineHeight::Absolute(iced::Pixels(line_height_px));

    let mut before_h = 0.0f32;
    for line_idx in 0..cursor.line {
        let line_cow = content.line(line_idx);
        let text_str = line_cow.as_ref().map(|c| c.text.as_ref()).unwrap_or("");
        if text_str.is_empty() {
            before_h += line_height_px;
        } else {
            before_h += measure_wrapped_text_height_lh(text_str, avail_w, font_size, lh, font)
                .max(line_height_px);
        }
    }

    let in_line_offset = if cursor.column == 0 {
        0.0
    } else {
        let line_cow = content.line(cursor.line);
        let text_str = line_cow.as_ref().map(|c| c.text.as_ref()).unwrap_or("");
        let prefix: String = text_str.chars().take(cursor.column).collect();
        if prefix.is_empty() {
            0.0
        } else {
            let ph = measure_wrapped_text_height_lh(&prefix, avail_w, font_size, lh, font);
            (ph - line_height_px).max(0.0)
        }
    };

    let y_top = top_padding + before_h + in_line_offset;
    (y_top, y_top + line_height_px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measure_cursor_y_range_tracks_multiline_and_wrapped_text() {
        let content = text_editor::Content::with_text("line1\nline2\nline3");
        let (top, bot) = measure_cursor_y_range(&content, 240.0, 14.0, 20.0, NUNITO_SEMIBOLD, 6.0);
        assert!(top >= 6.0);
        assert!((bot - top - 20.0).abs() < 0.01);

        let mut c2 = text_editor::Content::with_text("line1\nline2\nline3");
        c2.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
        let (top_end, bot_end) =
            measure_cursor_y_range(&c2, 240.0, 14.0, 20.0, NUNITO_SEMIBOLD, 6.0);
        assert!(top_end >= 45.0, "expected end cursor on 3rd line, got {top_end}");
        assert!((bot_end - top_end - 20.0).abs() < 0.01);

        let long_line = "word ".repeat(40);
        let mut c3 = text_editor::Content::with_text(&long_line);
        c3.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
        let (top_wrap, _) =
            measure_cursor_y_range(&c3, 180.0, 14.0, 20.0, NUNITO_SEMIBOLD, 6.0);
        assert!(top_wrap > 26.0, "expected wrapped cursor below line 1, got {top_wrap}");
    }

    #[test]
    fn compute_hotkeys_menu_height_scales_and_caps() {
        let h1 = compute_hotkeys_menu_height(1, false);
        let h1_err = compute_hotkeys_menu_height(1, true);
        let h10 = compute_hotkeys_menu_height(10, false);
        assert_eq!(h1, 84.0);
        assert_eq!(h1_err, 104.0);
        assert_eq!(h10, HOTKEYS_MAX_HEIGHT);
        assert_eq!(h1 % 4.0, 0.0);
        assert_eq!(h1_err % 4.0, 0.0);
        assert_eq!(h10 % 4.0, 0.0);
    }
}
