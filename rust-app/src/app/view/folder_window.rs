use iced::widget::{
    button, column, container, image as iced_image, rich_text, row, scrollable, space, span, text,
    text_editor, Id as WidgetId,
};
use iced::{Alignment, Color, Element, Length, Padding};

use crate::app::{App, Message};
use crate::constants::*;
use crate::icons::*;
use crate::layout::*;
use crate::models::*;
use crate::styles;
use crate::widgets::*;

impl App {
    pub(crate) fn view_folder_window(&self) -> Element<'_, Message> {
        let Some(folder_win_id) = self.folder_window_id else {
            return space().into();
        };
        let popup_alpha = self.popup_alpha(self.folder_window_id);

        if let Some(tid) = &self.folder_detail_task_id {
            let back_btn = button(
                container(
                    iced_image(icon_back())
                        .width(14)
                        .height(14)
                        .opacity(popup_alpha),
                )
                .align_x(iced::Alignment::Center)
                .align_y(iced::Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill),
            )
            .width(24)
            .height(24)
            .padding(0)
            .style(styles::icon_button_alpha(popup_alpha))
            .on_press(Message::FolderDetailBack);

            let title_str = if self.folder_detail_editing {
                "Редактирование"
            } else {
                "Просмотр"
            };

            let close_btn = button(
                container(
                    text("×")
                        .size(15)
                        .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
                )
                .align_x(iced::Alignment::Center)
                .align_y(iced::Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill),
            )
            .width(24)
            .height(24)
            .padding(0)
            .style(styles::icon_button_alpha(popup_alpha))
            .on_press(Message::CloseRequested(folder_win_id));

            let header = row![
                back_btn,
                text(title_str)
                    .size(13)
                    .font(NUNITO_BOLD)
                    .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha))
                    .width(Length::Fill),
                close_btn,
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .height(28);

            let body: Element<'_, Message> = if self.folder_detail_editing {
                let edit_lh =
                    iced::widget::text::LineHeight::Absolute(iced::Pixels(DETAIL_LINE_HEIGHT));
                let editor = text_editor(&self.folder_detail_content)
                    .id(WidgetId::new(FOLDER_DETAIL_INPUT_ID))
                    .on_action(Message::FolderDetailEditorAction)
                    .key_binding(editor_key_binding(Message::FolderDetailSubmit))
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .line_height(edit_lh)
                    .padding(Padding {
                        top: 6.0,
                        right: 8.0,
                        bottom: 6.0,
                        left: 6.0,
                    })
                    .size(14)
                    .height(Length::Shrink)
                    .min_height(DETAIL_LINE_HEIGHT)
                    .style(styles::transparent_text_editor_alpha(popup_alpha));

                let edit_scroll = scrollable(editor)
                    .id(WidgetId::new(FOLDER_EDIT_SCROLL_ID))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .direction(scrollable::Direction::Vertical(
                        scrollable::Scrollbar::new()
                            .width(4)
                            .scroller_width(4)
                            .margin(1.0),
                    ))
                    .on_scroll(Message::FolderDetailScrolled)
                    .style(styles::glass_scrollable);

                container(WheelCatcher::new(edit_scroll, Message::FolderDetailWheel))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .padding(Padding {
                        top: 2.0,
                        right: 6.0,
                        bottom: 2.0,
                        left: 0.0,
                    })
                    .clip(true)
                    .style(styles::glass_input_box(popup_alpha))
                    .into()
            } else {
                let task = self.tasks.iter().find(|t| &t.id == tid);
                let (body_str, completed) = match task {
                    Some(t) => (t.text.as_str(), t.completed),
                    None => ("", false),
                };
                let txt_color = styles::color_with_alpha(
                    if completed {
                        styles::TEXT_COMPLETED
                    } else {
                        styles::TEXT_PRIMARY
                    },
                    popup_alpha,
                );
                let body_text: iced::widget::text::Rich<'_, (), Message> =
                    rich_text![span(body_str).font(NUNITO_SEMIBOLD).color(txt_color)]
                        .size(14)
                        .line_height(iced::widget::text::LineHeight::Absolute(iced::Pixels(
                            DETAIL_LINE_HEIGHT,
                        )))
                        .wrapping(text::Wrapping::WordOrGlyph);

                let view_scroll = scrollable(
                    container(body_text)
                        .width(Length::Fill)
                        .padding(Padding {
                            top: 2.0,
                            right: 8.0,
                            bottom: 2.0,
                            left: 2.0,
                        }),
                )
                .id(WidgetId::new(FOLDER_VIEW_SCROLL_ID))
                .width(Length::Fill)
                .height(Length::Fill)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(4)
                        .scroller_width(4)
                        .margin(1.0),
                ))
                .on_scroll(Message::FolderDetailScrolled)
                .style(styles::glass_scrollable);

                WheelCatcher::new(view_scroll, Message::FolderDetailWheel).into()
            };

            return container(column![header, body].spacing(8))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(12)
                .style(styles::glass_window_container_alpha(
                    self.settings.darkness,
                    self.settings.blur_opacity,
                    popup_alpha,
                ))
                .into();
        }

        let folder_name = self
            .open_folder_id
            .as_ref()
            .and_then(|fid| self.folders.iter().find(|f| &f.id == fid))
            .map(|f| f.name.as_str())
            .unwrap_or("Проект");

        let add_btn = button(
            container(
                text("+")
                    .size(15)
                    .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
            )
            .align_x(iced::Alignment::Center)
            .align_y(iced::Alignment::Center)
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(24)
        .height(24)
        .padding(0)
        .style(move |theme, status| {
            if self.folder_is_input_open {
                styles::icon_button_active_alpha(popup_alpha)(theme, status)
            } else {
                styles::icon_button_alpha(popup_alpha)(theme, status)
            }
        })
        .on_press(Message::FolderToggleInput);

        let close_btn = button(
            container(
                text("×")
                    .size(15)
                    .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
            )
            .align_x(iced::Alignment::Center)
            .align_y(iced::Alignment::Center)
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(24)
        .height(24)
        .padding(0)
        .style(styles::icon_button_alpha(popup_alpha))
        .on_press(Message::CloseRequested(folder_win_id));

        let header = container(
            row![
                iced_image(icon_folder(true))
                    .width(14)
                    .height(14)
                    .opacity(popup_alpha),
                EllipsisTextWidget {
                    text: folder_name.to_string(),
                    size: 13.0,
                    font: NUNITO_BOLD,
                    color: styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha),
                    shrink: false,
                },
                add_btn,
                close_btn,
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .height(28),
        )
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 4.0,
        });

        let header_and_input: Element<'_, Message> = if self.folder_is_input_open || self.folder_input_anim > 0.0 {
            let alpha = ease_out_cubic(self.folder_input_anim).clamp(0.0, 1.0) * popup_alpha;
            let input_lh = iced::widget::text::LineHeight::Absolute(iced::Pixels(18.0));
            let avail_w = (DETAIL_WIDTH - 24.0 - 38.0 - 20.0).max(80.0);
            let text_h = measure_wrapped_text_height_lh(
                &self.folder_input_content.text(),
                avail_w,
                13.5,
                input_lh,
                NUNITO_SEMIBOLD,
            );
            let box_h = inline_input_box_height(text_h);
            let editor = text_editor(&self.folder_input_content)
                .id(WidgetId::new(FOLDER_TASK_INPUT_ID))
                .placeholder("Новая задача...")
                .on_action(Message::FolderInputEditorAction)
                .key_binding(editor_key_binding(Message::FolderInputSubmit))
                .wrapping(text::Wrapping::WordOrGlyph)
                .line_height(input_lh)
                .padding(Padding {
                    top: 5.0,
                    right: 10.0,
                    bottom: 1.0,
                    left: 10.0,
                })
                .size(13.5)
                .height(Length::Shrink)
                .min_height(18)
                .style(styles::transparent_text_editor_alpha(alpha));

            let scrollbar_cfg = if alpha < 0.999 {
                scrollable::Scrollbar::new().width(0).scroller_width(0)
            } else {
                scrollable::Scrollbar::new()
                    .width(4)
                    .scroller_width(4)
                    .margin(1.0)
            };

            let input_scroll = scrollable(editor)
                .id(WidgetId::new(FOLDER_INPUT_SCROLL_ID))
                .width(Length::Fill)
                .height(Length::Fill)
                .direction(scrollable::Direction::Vertical(scrollbar_cfg))
                .on_scroll(Message::FolderInputScrolled)
                .style(styles::glass_scrollable);

            let input_box = container(WheelCatcher::new(input_scroll, Message::FolderInputWheel))
                .width(Length::Fill)
                .height(box_h)
                .padding(Padding {
                    top: 2.0,
                    right: 6.0,
                    bottom: 2.0,
                    left: 0.0,
                })
                .clip(true)
                .style(styles::glass_input_box(alpha));

            let confirm_btn = button(
                container(
                    text("+")
                        .size(18)
                        .color(Color::from_rgba(1.0, 1.0, 1.0, alpha)),
                )
                .align_x(iced::Alignment::Center)
                .align_y(iced::Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill),
            )
            .width(32)
            .height(32)
            .padding(0)
            .style(styles::icon_button_active_alpha(alpha))
            .on_press(Message::FolderInputSubmit);

            let input_row = container(
                row![input_box, confirm_btn]
                    .spacing(6)
                    .align_y(Alignment::Start),
            )
            .padding(Padding {
                top: 8.0,
                right: 0.0,
                bottom: 0.0,
                left: 4.0,
            });

            let target_h = box_h + 8.0;
            let input_el: Element<'_, Message> = if alpha < 0.999 {
                let anim_h = (((target_h * alpha) / 4.0).ceil() * 4.0).clamp(4.0, target_h);
                container(input_row)
                    .width(Length::Fill)
                    .height(anim_h)
                    .clip(true)
                    .into()
            } else {
                input_row.into()
            };

            column![header, input_el].spacing(0).into()
        } else {
            header.into()
        };

        let open_fid_str = self.open_folder_id.as_deref().unwrap_or("");
        let dragging_folder_task_id = self
            .drag
            .as_ref()
            .filter(|d| matches!(&d.kind, DragKind::FolderTask(fid) if fid == open_fid_str))
            .map(|d| d.item_id.as_str());

        let folder_tasks: Vec<&TaskItem> = self
            .tasks
            .iter()
            .filter(|t| {
                t.folder_id == self.open_folder_id && Some(t.id.as_str()) != dragging_folder_task_id
            })
            .collect();

        let body: Element<'_, Message> = if folder_tasks.is_empty() && dragging_folder_task_id.is_none() {
            container(
                text("Нет задач")
                    .size(12)
                    .color(styles::color_with_alpha(styles::TEXT_MUTED, popup_alpha)),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::Alignment::Center)
            .align_y(iced::Alignment::Center)
            .into()
        } else {
            let mut list_col = column![].spacing(0).width(Length::Fill);
            let avail_w = (DETAIL_WIDTH - 20.0 - 16.0 - 24.0 - 22.0 - 8.0).max(60.0);
            let drag_card_h = self
                .drag
                .as_ref()
                .filter(|d| matches!(&d.kind, DragKind::FolderTask(fid) if fid == open_fid_str))
                .map(|d| d.card_height)
                .unwrap_or(44.0);

            if dragging_folder_task_id.is_some() {
                let (alpha, show_visual) = self
                    .drag
                    .as_ref()
                    .map(|d| (d.slot_anims.first().copied().unwrap_or(0.0), d.moved_from_origin))
                    .unwrap_or((0.0, false));
                if alpha > 0.001 {
                    let bottom_gap = if folder_tasks.is_empty() { 0.0 } else { 6.0 };
                    list_col = list_col.push(Self::render_drag_preview_slot(
                        drag_card_h,
                        0.0,
                        bottom_gap,
                        alpha,
                        show_visual,
                    ));
                }
            }

            for (idx, t) in folder_tasks.iter().enumerate() {
                let anim = self
                    .task_anims
                    .get(&t.id)
                    .copied()
                    .unwrap_or_else(TaskAnimState::steady);
                let appear_eased = ease_out_cubic(anim.appear);
                list_col = list_col.push(self.render_task_card_alpha(
                    t,
                    avail_w,
                    DragKind::FolderTask(open_fid_str.to_string()),
                    popup_alpha,
                ));
                if idx + 1 < folder_tasks.len() {
                    list_col = list_col.push(space().height((6.0 * appear_eased).round()));
                }

                if dragging_folder_task_id.is_some() {
                    let slot_idx = idx + 1;
                    let (alpha, show_visual) = self
                        .drag
                        .as_ref()
                        .map(|d| {
                            (
                                d.slot_anims.get(slot_idx).copied().unwrap_or(0.0),
                                d.moved_from_origin,
                            )
                        })
                        .unwrap_or((0.0, false));
                    if alpha > 0.001 {
                        let top_gap = if idx + 1 == folder_tasks.len() {
                            6.0
                        } else {
                            0.0
                        };
                        let bottom_gap = if idx + 1 < folder_tasks.len() {
                            6.0
                        } else {
                            0.0
                        };
                        list_col = list_col.push(Self::render_drag_preview_slot(
                            drag_card_h,
                            top_gap,
                            bottom_gap,
                            alpha,
                            show_visual,
                        ));
                    }
                }
            }
            let list_scroll = scrollable(
                container(list_col)
                    .width(Length::Fill)
                    .padding(Padding {
                        top: 0.0,
                        right: 12.0,
                        bottom: 0.0,
                        left: 4.0,
                    }),
            )
            .id(WidgetId::new(FOLDER_LIST_SCROLL_ID))
            .width(Length::Fill)
            .height(Length::Fill)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(4)
                    .scroller_width(4)
                    .margin(1.0),
            ))
            .on_scroll(Message::FolderListScrolled)
            .style(styles::glass_scrollable);

            let floating = self.drag.as_ref().and_then(|drag| {
                if !matches!(&drag.kind, DragKind::FolderTask(fid) if fid == open_fid_str) {
                    return None;
                }
                let vp = get_drag_viewport(false)?;
                let local_y = drag.cursor_pos.y - vp.y - drag.grab_offset_y;
                self.tasks
                    .iter()
                    .find(|t| t.id == drag.item_id)
                    .map(|t| (self.render_floating_task_card(t), local_y, drag.card_height))
            });

            DragListViewport::new(
                false,
                WheelCatcher::new(list_scroll, Message::FolderListWheel),
                floating,
            )
            .into()
        };

        let col = column![header_and_input, body].spacing(8);

        container(col)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: 12.0,
                right: 12.0,
                bottom: 12.0,
                left: 8.0,
            })
            .style(styles::glass_window_container_alpha(
                self.settings.darkness,
                self.settings.blur_opacity,
                popup_alpha,
            ))
            .into()
    }

}
