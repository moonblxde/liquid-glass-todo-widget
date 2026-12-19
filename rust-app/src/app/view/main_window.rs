use iced::mouse;
use iced::widget::{
    button, column, container, image as iced_image, mouse_area, row, scrollable, space, stack,
    text, text_editor, text_input, tooltip, Id as WidgetId,
};
use iced::window;
use iced::{Alignment, Color, Element, Length, Padding};

use crate::app::{App, Message};
use crate::constants::*;
use crate::icons::*;
use crate::layout::*;
use crate::models::*;
use crate::styles;
use crate::widgets::*;

impl App {
    pub(crate) fn view_main_window(&self) -> Element<'_, Message> {
        let header = self.view_header();

        let show_input = self.is_input_open || self.input_anim > 0.0;
        let header_and_input: Element<'_, Message> = if show_input {
            let eased = ease_out_cubic(self.input_anim);
            column![header, self.view_inline_input(eased)]
                .spacing(4)
                .into()
        } else {
            header
        };

        let content_col = column![header_and_input, self.view_task_list()].spacing(8);

        let main_card = container(content_col)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: 12.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0,
            })
            .style(styles::glass_window_container(
                self.settings.darkness,
                self.settings.blur_opacity,
            ));

        if self.drag.is_some() {
            main_card.into()
        } else {
            stack![main_card, self.view_resize_handles()].into()
        }
    }


    pub(crate) fn view_header(&self) -> Element<'_, Message> {
        let active_tasks = self
            .tasks
            .iter()
            .filter(|t| !self.task_anims.get(&t.id).is_some_and(|a| a.removing));
        let mut total = 0usize;
        let mut completed = 0usize;
        for t in active_tasks {
            total += 1;
            if t.completed {
                completed += 1;
            }
        }

        let progress_content: Element<'_, Message> = if total > 0 {
            let ratio_milli = ((completed as f32 / total as f32) * 1000.0).round() as u16;
            let bar_inner: Element<'_, Message> = if ratio_milli == 0 {
                space().width(Length::Fill).height(6).into()
            } else if ratio_milli >= 1000 {
                container(space().width(Length::Fill).height(6))
                    .width(Length::Fill)
                    .height(6)
                    .style(styles::progress_fill)
                    .into()
            } else {
                row![
                    container(space().width(Length::Fill).height(6))
                        .width(Length::FillPortion(ratio_milli))
                        .height(6)
                        .style(styles::progress_fill),
                    space()
                        .width(Length::FillPortion(1000 - ratio_milli))
                        .height(6),
                ]
                .width(Length::Fill)
                .height(6)
                .into()
            };

            let track = container(bar_inner)
                .width(Length::Fill)
                .height(6)
                .style(styles::progress_track);

            container(
                column![
                    container(
                        text(format!("{}/{}", completed, total))
                            .size(12)
                            .line_height(text::LineHeight::Absolute(iced::Pixels(16.0)))
                            .font(NUNITO_BOLD)
                            .color(styles::TEXT_PRIMARY),
                    )
                    .width(Length::Fill)
                    .height(16)
                    .align_x(iced::Alignment::Center)
                    .align_y(iced::Alignment::Center),
                    track,
                ]
                .spacing(4)
                .width(Length::Fill),
            )
            .width(Length::Fill)
            .height(28)
            .align_y(iced::Alignment::Center)
            .into()
        } else {
            space().width(Length::Fill).height(28).into()
        };

        let left_drag = mouse_area(
            container(progress_content)
                .width(Length::Fill)
                .padding(Padding {
                    top: 0.0,
                    right: 8.0,
                    bottom: 0.0,
                    left: 4.0,
                })
                .align_y(iced::Alignment::Center),
        )
        .on_press(Message::StartDrag);

        let pin_btn = button(
            container(iced_image(icon_pin(self.always_on_top)).width(14).height(14))
                .align_x(iced::Alignment::Center)
                .align_y(iced::Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(24)
        .height(24)
        .padding(0)
        .style(if self.always_on_top {
            styles::icon_button_active
        } else {
            styles::icon_button
        })
        .on_press(Message::ToggleAlwaysOnTop);

        let has_completed = completed > 0;
        let clear_btn_base = button(
            container(
                iced_image(icon_trash(has_completed, has_completed && self.clear_btn_hovered))
                    .width(14)
                    .height(14),
            )
            .align_x(iced::Alignment::Center)
            .align_y(iced::Alignment::Center)
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(24)
        .height(24)
        .padding(0)
        .style(if has_completed {
            styles::clear_button
        } else {
            styles::icon_button_disabled
        });
        let clear_btn: Element<'_, Message> = if has_completed {
            let hoverable = mouse_area(clear_btn_base.on_press(Message::ClearCompleted))
                .on_enter(Message::ClearBtnHover(true))
                .on_exit(Message::ClearBtnHover(false));
            tooltip::Tooltip::new(
                hoverable,
                text("Очистить выполненные")
                    .size(12)
                    .font(NUNITO_SEMIBOLD)
                    .color(styles::TEXT_PRIMARY),
                tooltip::Position::Bottom,
            )
            .gap(4)
            .padding(6)
            .delay(std::time::Duration::from_millis(1500))
            .style(styles::glass_tooltip(self.settings.darkness))
            .into()
        } else {
            clear_btn_base.into()
        };

        let add_btn = button(
            container(text("+").size(15))
                .align_x(iced::Alignment::Center)
                .align_y(iced::Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(24)
        .height(24)
        .padding(0)
        .style(if self.is_input_open {
            styles::icon_button_active
        } else {
            styles::icon_button
        })
        .on_press(Message::ToggleInput);

        let menu_open = self.menu_window_id.is_some();
        let show_update_dot = matches!(
            self.update_state,
            crate::updater::UpdateState::Available(_)
                | crate::updater::UpdateState::Downloading { .. }
                | crate::updater::UpdateState::Installing
        );
        let gear_inner: Element<'_, Message> = if show_update_dot {
            stack![
                container(iced_image(icon_gear(menu_open)).width(14).height(14))
                    .align_x(iced::Alignment::Center)
                    .align_y(iced::Alignment::Center)
                    .width(Length::Fill)
                    .height(Length::Fill),
                container(
                    container(space().width(6).height(6))
                        .width(6)
                        .height(6)
                        .style(styles::update_dot_badge)
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding {
                    top: 3.0,
                    right: 3.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .align_x(iced::Alignment::End)
                .align_y(iced::Alignment::Start),
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            container(iced_image(icon_gear(menu_open)).width(14).height(14))
                .align_x(iced::Alignment::Center)
                .align_y(iced::Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        };
        let menu_btn = button(gear_inner)
        .width(24)
        .height(24)
        .padding(0)
        .style(if menu_open {
            styles::icon_button_active
        } else {
            styles::icon_button
        })
        .on_press(Message::OpenOptionsMenu);

        let close_btn = button(
            container(text("×").size(15))
                .align_x(iced::Alignment::Center)
                .align_y(iced::Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(24)
        .height(24)
        .padding(0)
        .style(styles::icon_button)
        .on_press(Message::QuitApp);

        row![
            left_drag,
            row![clear_btn, add_btn, pin_btn, menu_btn, close_btn]
                .spacing(4)
                .align_y(Alignment::Center)
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    }

    pub(crate) fn view_inline_input(&self, eased: f32) -> Element<'_, Message> {
        let alpha = eased.clamp(0.0, 1.0);
        let input_lh = iced::widget::text::LineHeight::Absolute(iced::Pixels(18.0));
        let box_h = self.inline_input_current_box_height();

        let editor = text_editor(&self.input_content)
            .id(WidgetId::new(NEW_TASK_INPUT_ID))
            .placeholder("Новая задача...")
            .on_action(Message::InputEditorAction)
            .key_binding(editor_key_binding(Message::InputSubmit))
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
            .id(WidgetId::new(INPUT_SCROLL_ID))
            .width(Length::Fill)
            .height(Length::Fill)
            .direction(scrollable::Direction::Vertical(scrollbar_cfg))
            .on_scroll(Message::InputScrolled)
            .style(styles::glass_scrollable);

        let editor_with_scroll: Element<'_, Message> =
            WheelCatcher::new(input_scroll, Message::InputWheel).into();

        let input_box = container(editor_with_scroll)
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
        .on_press(Message::InputSubmit);

        let selected_folder_name = self
            .input_target_folder_id
            .as_ref()
            .and_then(|fid| self.folders.iter().find(|f| &f.id == fid))
            .map(|f| f.name.clone())
            .unwrap_or_else(|| String::from("Без проекта"));
        let folder_selected = self.input_target_folder_id.is_some();

        let max_chip_w = (self.bounds.width - 28.0).max(100.0);
        let max_chip_text_w = (max_chip_w - 48.0).max(40.0);
        let chip_row = row![
            iced_image(icon_folder(folder_selected))
                .width(13)
                .height(13)
                .opacity(alpha),
            container(EllipsisTextWidget {
                text: selected_folder_name,
                size: 12.0,
                font: NUNITO_SEMIBOLD,
                color: Color {
                    a: if folder_selected {
                        styles::TEXT_PRIMARY.a * alpha
                    } else {
                        styles::TEXT_SECONDARY.a * alpha
                    },
                    ..if folder_selected {
                        styles::TEXT_PRIMARY
                    } else {
                        styles::TEXT_SECONDARY
                    }
                },
                shrink: true,
            })
            .max_width(max_chip_text_w),
            text("▾")
                .size(11)
                .color(Color {
                    a: styles::TEXT_MUTED.a * alpha,
                    ..styles::TEXT_MUTED
                }),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Shrink);

        let project_chip = container(
            button(
                container(chip_row)
                    .height(Length::Fill)
                    .align_y(iced::Alignment::Center),
            )
            .width(Length::Shrink)
            .height(24)
            .padding(Padding {
                top: 0.0,
                right: 8.0,
                bottom: 0.0,
                left: 8.0,
            })
            .style(styles::project_selector_chip(
                self.inline_picker_window_id.is_some() || folder_selected,
                alpha,
            ))
            .on_press(Message::ToggleInlineProjectPicker),
        )
        .max_width(max_chip_w);

        let project_chip_row = container(project_chip)
            .width(Length::Fill)
            .align_x(iced::Alignment::Start);

        let content = container(
            column![
                row![input_box, confirm_btn]
                    .spacing(6)
                    .align_y(Alignment::Start),
                project_chip_row,
            ]
            .spacing(4)
            .width(Length::Fill),
        )
        .padding(Padding {
            top: 4.0,
            right: 0.0,
            bottom: 4.0,
            left: 4.0,
        })
        .width(Length::Fill);

        if alpha < 0.999 {
            let full_h = box_h + 28.0 + 8.0;
            let anim_h = (((full_h * alpha) / 4.0).ceil() * 4.0).clamp(4.0, 160.0);
            container(content)
                .width(Length::Fill)
                .height(anim_h)
                .clip(true)
                .into()
        } else {
            container(content).width(Length::Fill).into()
        }
    }

    pub(crate) fn render_drag_preview_slot<'a>(
        card_h: f32,
        top_gap: f32,
        bottom_gap: f32,
        alpha: f32,
        show_visual: bool,
    ) -> Element<'a, Message> {
        let eased = ease_out_cubic(alpha);
        let total_h = ((card_h + top_gap + bottom_gap) * eased).max(1.0);
        if !show_visual {
            return space().width(Length::Fill).height(total_h).into();
        }
        let slot_box = container(space().width(Length::Fill).height(card_h))
            .width(Length::Fill)
            .height(card_h)
            .style(styles::drag_preview_slot(eased));
        container(
            container(slot_box)
                .width(Length::Fill)
                .padding(Padding {
                    top: top_gap,
                    right: 0.0,
                    bottom: bottom_gap,
                    left: 0.0,
                }),
        )
        .width(Length::Fill)
        .height(total_h)
        .clip(true)
        .into()
    }

    pub(crate) fn render_floating_task_card<'a>(&'a self, task: &'a TaskItem) -> Element<'a, Message> {
        let task_body = TaskBodyWidget {
            task_id: task.id.clone(),
            text: task.text.clone(),
            completed: task.completed,
            appear_alpha: 1.0,
            drag_active: true,
        };
        let check_icon: Element<'a, Message> = if task.completed {
            text("✓").size(13).font(NUNITO_EXTRABOLD).into()
        } else {
            text("").size(13).into()
        };
        let check = container(check_icon)
            .width(22)
            .height(22)
            .align_x(iced::Alignment::Center)
            .align_y(iced::Alignment::Center)
            .style(move |theme| {
                let s = styles::check_button_alpha(task.completed, 1.0)(
                    theme,
                    iced::widget::button::Status::Active,
                );
                container::Style {
                    background: s.background,
                    text_color: Some(s.text_color),
                    border: s.border,
                    ..Default::default()
                }
            });

        let card_row = row![task_body, check]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);

        container(card_row)
            .width(Length::Fill)
            .padding([8, 12])
            .style(styles::task_card_dragging(task.completed))
            .into()
    }

    pub(crate) fn render_floating_folder_card<'a>(
        &'a self,
        folder: &'a FolderItem,
    ) -> Element<'a, Message> {
        let is_open = self.folder_window_id.is_some()
            && self.open_folder_id.as_deref() == Some(folder.id.as_str());
        container(
            row![
                iced_image(icon_folder(is_open)).width(15).height(15),
                EllipsisTextWidget {
                    text: folder.name.clone(),
                    size: 14.0,
                    font: NUNITO_SEMIBOLD,
                    color: styles::TEXT_PRIMARY,
                    shrink: false,
                },
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([8, 12])
        .style(styles::task_card_dragging(false))
        .into()
    }

    pub(crate) fn render_task_card<'a>(
        &'a self,
        task: &'a TaskItem,
        avail_text_w: f32,
        drag_kind: DragKind,
    ) -> Element<'a, Message> {
        self.render_task_card_alpha(task, avail_text_w, drag_kind, 1.0)
    }

    pub(crate) fn render_task_card_alpha<'a>(
        &'a self,
        task: &'a TaskItem,
        avail_text_w: f32,
        drag_kind: DragKind,
        extra_alpha: f32,
    ) -> Element<'a, Message> {
        let line_h = iced::widget::text::LineHeight::default()
            .to_absolute(iced::Pixels(14.0))
            .0;
        let anim = self
            .task_anims
            .get(&task.id)
            .copied()
            .unwrap_or_else(TaskAnimState::steady);
        let appear_raw = ease_out_cubic(anim.appear);
        let appear_eased = appear_raw * extra_alpha.clamp(0.0, 1.0);
        let hover_eased = ease_out_cubic(anim.hover);
        let is_editing = self.editing_id.as_deref() == Some(&task.id);

        let task_body: Element<'a, Message> = if is_editing {
            let edit_lh = iced::widget::text::LineHeight::Absolute(iced::Pixels(18.0));
            let edit_text_h = measure_wrapped_text_height_lh(
                &self.editing_content.text(),
                avail_text_w - 22.0,
                13.5,
                edit_lh,
                NUNITO_SEMIBOLD,
            );
            let edit_box_h = (((edit_text_h + 14.0) / 4.0).ceil() * 4.0).clamp(32.0, 128.0);

            let editor = text_editor(&self.editing_content)
                .id(WidgetId::new(EDIT_TASK_INPUT_ID))
                .on_action(Message::EditingEditorAction)
                .key_binding(editor_key_binding(Message::EditingSubmit))
                .wrapping(text::Wrapping::WordOrGlyph)
                .line_height(edit_lh)
                .padding(Padding {
                    top: 6.0,
                    right: 8.0,
                    bottom: 2.0,
                    left: 10.0,
                })
                .size(13.5)
                .height(Length::Shrink)
                .min_height(18)
                .style(styles::transparent_text_editor_alpha(appear_eased));

            let edit_scroll = scrollable(editor)
                .id(WidgetId::new(EDIT_INLINE_SCROLL_ID))
                .width(Length::Fill)
                .height(Length::Fill)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(4)
                        .scroller_width(4)
                        .margin(1.0),
                ))
                .on_scroll(Message::EditScrolled)
                .style(styles::glass_scrollable);

            let editor_with_scroll: Element<'a, Message> =
                WheelCatcher::new(edit_scroll, Message::EditWheel).into();

            container(editor_with_scroll)
                .width(Length::Fill)
                .height(edit_box_h)
                .padding(Padding {
                    top: 2.0,
                    right: 6.0,
                    bottom: 2.0,
                    left: 0.0,
                })
                .clip(true)
                .style(styles::glass_input_box(appear_eased))
                .into()
        } else {
            TaskBodyWidget {
                task_id: task.id.clone(),
                text: task.text.clone(),
                completed: task.completed,
                appear_alpha: appear_eased,
                drag_active: self.drag.is_some(),
            }
            .into()
        };

        let id_for_check = task.id.clone();
        let check_icon: Element<'a, Message> = if task.completed {
            text("✓").size(13).font(NUNITO_EXTRABOLD).into()
        } else {
            text("").size(13).into()
        };
        let check = button(
            container(check_icon)
                .align_x(iced::Alignment::Center)
                .align_y(iced::Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(22)
        .height(22)
        .padding(0)
        .style(styles::check_button_alpha(task.completed, appear_eased))
        .on_press(Message::ToggleComplete(id_for_check, !task.completed));

        let card_row = row![task_body, check]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);

        let card = container(card_row)
            .width(Length::Fill)
            .padding([8, 12])
            .style(styles::task_card_animated(
                task.completed,
                hover_eased,
                appear_eased,
            ));

        let interactive_card = mouse_area(card)
            .on_enter(Message::TaskHover(task.id.clone(), true))
            .on_exit(Message::TaskHover(task.id.clone(), false))
            .on_right_press(Message::OpenTaskContextMenu(task.id.clone()));

        let draggable_card: Element<'a, Message> = DragItemHandle::new(
            format!("t:{}", task.id),
            drag_kind,
            task.id.clone(),
            !is_editing && !anim.removing,
            None,
            Message::DragStart,
            interactive_card,
        )
        .into();

        if appear_raw < 0.999 {
            let raw_h = measure_wrapped_text_height(&task.text, avail_text_w, 14.0, NUNITO_SEMIBOLD);
            let body_h = raw_h.clamp(22.0, line_h * 2.15);
            let natural_card_h = (body_h + 18.0).max(38.0);
            container(draggable_card)
                .width(Length::Fill)
                .height((natural_card_h * appear_raw).max(1.0))
                .clip(true)
                .into()
        } else {
            draggable_card
        }
    }

    pub(crate) fn view_task_list(&self) -> Element<'_, Message> {
        let mut list_col = column![].spacing(0).width(Length::Fill);
        let avail_text_w = (self.bounds.width - 24.0 - 16.0 - 24.0 - 22.0 - 8.0).max(60.0);

        list_col = list_col.push(HeightProbe::new(
            "hdr:projects",
            container(
                text("Проекты")
                    .size(12)
                    .font(NUNITO_BOLD)
                    .color(styles::TEXT_SECONDARY),
            )
            .padding(Padding {
                top: 2.0,
                right: 0.0,
                bottom: 6.0,
                left: 0.0,
            }),
        ));

        let dragging_folder_id = self
            .drag
            .as_ref()
            .filter(|d| d.kind == DragKind::Folder)
            .map(|d| d.item_id.as_str());

        if self.folders.is_empty() {
            list_col = list_col.push(HeightProbe::new(
                "empty:projects",
                container(text("Нет проектов").size(12).color(styles::TEXT_MUTED)).padding(
                    Padding {
                        top: 2.0,
                        right: 0.0,
                        bottom: 8.0,
                        left: 0.0,
                    },
                ),
            ));
        } else {
            let visible_folders: Vec<&FolderItem> = self
                .folders
                .iter()
                .filter(|f| Some(f.id.as_str()) != dragging_folder_id)
                .collect();

            let folder_drag_card_h = self
                .drag
                .as_ref()
                .filter(|d| d.kind == DragKind::Folder)
                .map(|d| d.card_height)
                .unwrap_or(36.0);

            if dragging_folder_id.is_some() {
                let (alpha, show_visual) = self
                    .drag
                    .as_ref()
                    .map(|d| (d.slot_anims.first().copied().unwrap_or(0.0), d.moved_from_origin))
                    .unwrap_or((0.0, false));
                if alpha > 0.001 {
                    let bottom_gap = if visible_folders.is_empty() { 0.0 } else { 6.0 };
                    list_col = list_col.push(Self::render_drag_preview_slot(
                        folder_drag_card_h,
                        0.0,
                        bottom_gap,
                        alpha,
                        show_visual,
                    ));
                }
            }

            for (idx, folder) in visible_folders.iter().enumerate() {
                let hover_eased =
                    ease_out_cubic(self.folder_anims.get(&folder.id).copied().unwrap_or(0.0));
                let drop_eased = ease_out_cubic(
                    self.drag
                        .as_ref()
                        .and_then(|d| d.folder_drop_anims.get(&folder.id).copied())
                        .unwrap_or(0.0),
                );
                let is_open = self.folder_window_id.is_some()
                    && self.open_folder_id.as_deref() == Some(folder.id.as_str());
                let is_renaming = self.editing_folder_id.as_deref() == Some(folder.id.as_str());

                let name_el: Element<'_, Message> = if is_renaming {
                    text_input("Название...", &self.editing_folder_name)
                        .id(WidgetId::new(FOLDER_RENAME_INPUT_ID))
                        .on_input(Message::FolderRenameChanged)
                        .on_submit(Message::FolderRenameSubmit)
                        .size(14)
                        .padding(Padding {
                            top: 5.0,
                            right: 6.0,
                            bottom: 3.0,
                            left: 6.0,
                        })
                        .width(Length::Fill)
                        .style(styles::glass_text_input)
                        .into()
                } else {
                    EllipsisTextWidget {
                        text: folder.name.clone(),
                        size: 14.0,
                        font: NUNITO_SEMIBOLD,
                        color: styles::TEXT_PRIMARY,
                        shrink: false,
                    }
                    .into()
                };

                let card = container(
                    row![
                        iced_image(icon_folder(is_open)).width(15).height(15),
                        name_el,
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                )
                .width(Length::Fill)
                .padding([8, 12])
                .style(styles::folder_card_animated(hover_eased, drop_eased));

                let interactive = mouse_area(card)
                    .on_enter(Message::FolderHover(folder.id.clone(), true))
                    .on_exit(Message::FolderHover(folder.id.clone(), false))
                    .on_right_press(Message::OpenFolderContextMenu(folder.id.clone()));

                let draggable_folder = DragItemHandle::new(
                    format!("f:{}", folder.id),
                    DragKind::Folder,
                    folder.id.clone(),
                    !is_renaming,
                    if is_renaming {
                        None
                    } else {
                        Some(Message::OpenFolder(folder.id.clone()))
                    },
                    Message::DragStart,
                    interactive,
                );

                list_col = list_col.push(draggable_folder);
                if idx + 1 < visible_folders.len() {
                    list_col = list_col.push(space().height(6));
                }

                if dragging_folder_id.is_some() {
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
                        let top_gap = if idx + 1 == visible_folders.len() {
                            6.0
                        } else {
                            0.0
                        };
                        let bottom_gap = if idx + 1 < visible_folders.len() {
                            6.0
                        } else {
                            0.0
                        };
                        list_col = list_col.push(Self::render_drag_preview_slot(
                            folder_drag_card_h,
                            top_gap,
                            bottom_gap,
                            alpha,
                            show_visual,
                        ));
                    }
                }
            }
        }

        list_col = list_col.push(HeightProbe::new(
            "hdr:tasks",
            container(
                text("Задачи")
                    .size(12)
                    .font(NUNITO_BOLD)
                    .color(styles::TEXT_SECONDARY),
            )
            .padding(Padding {
                top: 10.0,
                right: 0.0,
                bottom: 6.0,
                left: 0.0,
            }),
        ));

        let dragging_root_task_id = self
            .drag
            .as_ref()
            .filter(|d| d.kind == DragKind::RootTask)
            .map(|d| d.item_id.as_str());

        let root_tasks: Vec<&TaskItem> = self
            .tasks
            .iter()
            .filter(|t| t.folder_id.is_none() && Some(t.id.as_str()) != dragging_root_task_id)
            .collect();

        if root_tasks.is_empty() && dragging_root_task_id.is_none() {
            list_col = list_col.push(
                container(text("Нет задач").size(12).color(styles::TEXT_MUTED)).padding(
                    Padding {
                        top: 2.0,
                        right: 0.0,
                        bottom: 4.0,
                        left: 0.0,
                    },
                ),
            );
        } else {
            let task_drag_card_h = self
                .drag
                .as_ref()
                .filter(|d| d.kind == DragKind::RootTask)
                .map(|d| d.card_height)
                .unwrap_or(44.0);

            if dragging_root_task_id.is_some() {
                let (alpha, show_visual) = self
                    .drag
                    .as_ref()
                    .map(|d| (d.slot_anims.first().copied().unwrap_or(0.0), d.moved_from_origin))
                    .unwrap_or((0.0, false));
                if alpha > 0.001 {
                    let bottom_gap = if root_tasks.is_empty() { 0.0 } else { 6.0 };
                    list_col = list_col.push(Self::render_drag_preview_slot(
                        task_drag_card_h,
                        0.0,
                        bottom_gap,
                        alpha,
                        show_visual,
                    ));
                }
            }

            for (idx, task) in root_tasks.iter().enumerate() {
                let anim = self
                    .task_anims
                    .get(&task.id)
                    .copied()
                    .unwrap_or_else(TaskAnimState::steady);
                let appear_eased = ease_out_cubic(anim.appear);
                list_col = list_col.push(self.render_task_card(
                    task,
                    avail_text_w,
                    DragKind::RootTask,
                ));
                if idx + 1 < root_tasks.len() {
                    list_col = list_col.push(space().height((6.0 * appear_eased).round()));
                }

                if dragging_root_task_id.is_some() {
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
                        let top_gap = if idx + 1 == root_tasks.len() { 6.0 } else { 0.0 };
                        let bottom_gap = if idx + 1 < root_tasks.len() { 6.0 } else { 0.0 };
                        list_col = list_col.push(Self::render_drag_preview_slot(
                            task_drag_card_h,
                            top_gap,
                            bottom_gap,
                            alpha,
                            show_visual,
                        ));
                    }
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
        .id(WidgetId::new(MAIN_LIST_SCROLL_ID))
        .width(Length::Fill)
        .height(Length::Fill)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .margin(1.0),
        ))
        .on_scroll(Message::MainListScrolled)
        .style(styles::glass_scrollable);

        let floating = self.drag.as_ref().and_then(|drag| {
            let vp = get_drag_viewport(true)?;
            let local_y = drag.cursor_pos.y - vp.y - drag.grab_offset_y;
            match &drag.kind {
                DragKind::RootTask => self
                    .tasks
                    .iter()
                    .find(|t| t.id == drag.item_id)
                    .map(|t| (self.render_floating_task_card(t), local_y, drag.card_height)),
                DragKind::Folder => self
                    .folders
                    .iter()
                    .find(|f| f.id == drag.item_id)
                    .map(|f| (self.render_floating_folder_card(f), local_y, drag.card_height)),
                DragKind::FolderTask(_) => None,
            }
        });

        DragListViewport::new(
            true,
            WheelCatcher::new(list_scroll, Message::MainListWheel),
            floating,
        )
        .into()
    }


    pub(crate) fn view_resize_handles(&self) -> Element<'_, Message> {
        let edge_thickness = 5.0;
        let corner_size = 10.0;

        let handle = |w: Length, h: Length, dir: window::Direction, cursor: mouse::Interaction| {
            mouse_area(space().width(w).height(h))
                .on_press(Message::DragResize(dir))
                .interaction(cursor)
        };

        let top_row = row![
            handle(
                Length::Fixed(corner_size),
                Length::Fixed(edge_thickness),
                window::Direction::NorthWest,
                mouse::Interaction::ResizingDiagonallyDown,
            ),
            handle(
                Length::Fill,
                Length::Fixed(edge_thickness),
                window::Direction::North,
                mouse::Interaction::ResizingVertically,
            ),
            handle(
                Length::Fixed(corner_size),
                Length::Fixed(edge_thickness),
                window::Direction::NorthEast,
                mouse::Interaction::ResizingDiagonallyUp,
            ),
        ]
        .width(Length::Fill);

        let middle_row = row![
            handle(
                Length::Fixed(edge_thickness),
                Length::Fill,
                window::Direction::West,
                mouse::Interaction::ResizingHorizontally,
            ),
            space().width(Length::Fill).height(Length::Fill),
            handle(
                Length::Fixed(edge_thickness),
                Length::Fill,
                window::Direction::East,
                mouse::Interaction::ResizingHorizontally,
            ),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        let bottom_row = row![
            handle(
                Length::Fixed(corner_size),
                Length::Fixed(edge_thickness),
                window::Direction::SouthWest,
                mouse::Interaction::ResizingDiagonallyUp,
            ),
            handle(
                Length::Fill,
                Length::Fixed(edge_thickness),
                window::Direction::South,
                mouse::Interaction::ResizingVertically,
            ),
            handle(
                Length::Fixed(corner_size),
                Length::Fixed(edge_thickness),
                window::Direction::SouthEast,
                mouse::Interaction::ResizingDiagonallyDown,
            ),
        ]
        .width(Length::Fill);

        column![top_row, middle_row, bottom_row]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}
