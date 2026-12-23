use iced::widget::{
    button, canvas, column, container, image as iced_image, mouse_area, rich_text, row,
    scrollable, slider, space, span, stack, text, text_editor, text_input, Id as WidgetId,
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
    pub(crate) fn view_undo_window(&self) -> Element<'_, Message> {
        let Some(toast) = &self.undo_toast else {
            return space().into();
        };
        let elapsed = toast.created_at.elapsed().as_secs_f32();
        let remaining = (UNDO_DURATION_SECS - elapsed).ceil().clamp(1.0, 5.0) as u8;
        let progress = undo_progress(elapsed);
        let undo_label = if toast.tasks.is_empty() && !toast.folders.is_empty() {
            String::from("Удалён проект")
        } else {
            format!("Удалено: {}", toast.tasks.len())
        };

        let popup_alpha = self.popup_alpha(self.undo_window_id);
        let ring_stack = stack![
            canvas(UndoRingCanvas {
                progress,
                alpha: popup_alpha,
            })
            .width(24)
            .height(24),
            container(
                text(format!("{}", remaining))
                    .size(11)
                    .font(NUNITO_EXTRABOLD)
                    .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha))
            )
            .width(24)
            .height(24)
            .padding(Padding {
                top: 2.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            })
            .align_x(iced::Alignment::Center)
            .align_y(iced::Alignment::Center),
        ]
        .width(24)
        .height(24);

        let cancel_btn = button(
            container(
                text("Отмена")
                    .size(12)
                    .font(NUNITO_BOLD)
                    .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
            )
            .height(Length::Fill)
            .padding(Padding {
                top: 1.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            })
            .align_x(iced::Alignment::Center)
            .align_y(iced::Alignment::Center),
        )
        .height(26)
        .padding([0, 10])
        .style(styles::icon_button_alpha(popup_alpha))
        .on_press(Message::UndoDelete);

        container(
            row![
                ring_stack,
                text(undo_label)
                    .size(12)
                    .font(NUNITO_SEMIBOLD)
                    .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha))
                    .width(Length::Fill),
                cancel_btn,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([0, 12])
        .align_y(iced::Alignment::Center)
        .style(styles::glass_window_container_alpha(
            self.settings.darkness,
            100,
            popup_alpha,
        ))
        .into()
    }

    pub(crate) fn view_detail_window(&self) -> Element<'_, Message> {
        let popup_alpha = self.popup_alpha(self.detail_window_id);
        let title_str = if self.detail_editing {
            "Редактирование"
        } else {
            "Просмотр"
        };
        let header = text(title_str)
            .size(13)
            .font(NUNITO_BOLD)
            .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha));

        let content: Element<'_, Message> = if self.detail_editing {
            let edit_lh =
                iced::widget::text::LineHeight::Absolute(iced::Pixels(DETAIL_LINE_HEIGHT));
            let editor = text_editor(&self.detail_content)
                .id(WidgetId::new(DETAIL_TASK_INPUT_ID))
                .on_action(Message::DetailEditorAction)
                .key_binding(editor_key_binding(Message::DetailSubmit))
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

            let edit_scrollable = scrollable(editor)
                .id(WidgetId::new(DETAIL_EDIT_SCROLL_ID))
                .width(Length::Fill)
                .height(Length::Fill)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new().width(4).scroller_width(4).margin(1.0),
                ))
                .on_scroll(Message::DetailViewScrolled)
                .style(styles::glass_scrollable);

            let caught: Element<'_, Message> =
                WheelCatcher::new(edit_scrollable, Message::DetailViewWheel).into();

            container(caught)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding {
                    top: 2.0,
                    right: 6.0,
                    bottom: 2.0,
                    left: 2.0,
                })
                .clip(true)
                .style(styles::glass_input_box(popup_alpha))
                .into()
        } else {
            let task = self
                .detail_task_id
                .as_ref()
                .and_then(|id| self.tasks.iter().find(|t| &t.id == id));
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
            let body_text: iced::widget::text::Rich<'_, (), Message> = rich_text![
                span(body_str)
                    .font(NUNITO_SEMIBOLD)
                    .color(txt_color)
            ]
            .size(14)
            .line_height(iced::widget::text::LineHeight::Absolute(iced::Pixels(
                DETAIL_LINE_HEIGHT,
            )))
            .wrapping(text::Wrapping::WordOrGlyph);

            let detail_scrollable = scrollable(
                container(body_text)
                    .width(Length::Fill)
                    .padding(Padding {
                        top: 2.0,
                        right: 8.0,
                        bottom: 2.0,
                        left: 2.0,
                    }),
            )
            .id(WidgetId::new(DETAIL_VIEW_SCROLL_ID))
            .width(Length::Fill)
            .height(Length::Fill)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(4)
                    .scroller_width(4)
                    .margin(1.0),
            ))
            .on_scroll(Message::DetailViewScrolled)
            .style(styles::glass_scrollable);

            WheelCatcher::new(detail_scrollable, Message::DetailViewWheel).into()
        };

        container(column![header, content].spacing(8))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(12)
            .style(styles::glass_window_container_alpha(
                self.settings.darkness,
                self.settings.blur_opacity,
                popup_alpha,
            ))
            .into()
    }

    pub(crate) fn view_context_menu(&self) -> Element<'_, Message> {
        let popup_alpha = self.popup_alpha(self.menu_window_id);
        let menu_item = |label: &'static str,
                         checked: Option<bool>,
                         danger: bool,
                         msg: Message|
         -> Element<'_, Message> {
            let mut row_content = row![
                text(label)
                    .size(13)
                    .font(NUNITO_SEMIBOLD)
                    .width(Length::Fill)
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill);

            if let Some(is_on) = checked {
                row_content = row_content.push(
                    text(if is_on { "✓" } else { "" })
                        .size(13)
                        .font(NUNITO_EXTRABOLD),
                );
            }

            button(
                container(row_content)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_y(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .height(28)
            .padding([0, 8])
            .style(move |theme, status| {
                if danger {
                    styles::menu_item_danger_alpha(popup_alpha)(theme, status)
                } else {
                    styles::menu_item_button_alpha(popup_alpha)(theme, status)
                }
            })
            .on_press(msg)
            .into()
        };

        let separator = || {
            container(
                container(space().width(Length::Fill).height(SEPARATOR_HEIGHT))
                    .width(Length::Fill)
                    .height(SEPARATOR_HEIGHT)
                    .style(styles::menu_separator_alpha(popup_alpha)),
            )
            .padding([2, 4])
        };

        if self.settings_subpage == SettingsSubpage::Hotkeys {
            let back_btn = button(
                container(iced_image(icon_back()).width(12).height(12).opacity(popup_alpha))
                    .align_x(iced::Alignment::Center)
                    .align_y(iced::Alignment::Center)
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .width(24)
            .height(24)
            .padding(0)
            .style(styles::icon_button_alpha(popup_alpha))
            .on_press(Message::CloseHotkeysSettings);

            let top_bar = row![
                back_btn,
                text("Горячие клавиши")
                    .size(13)
                    .font(NUNITO_BOLD)
                    .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .height(24);

            let is_recording = self.recording_hotkey == Some(HotkeyAction::QuickAdd);
            let is_info_hovered = self.hotkey_info_hovered == Some(HotkeyAction::QuickAdd);
            let key_label = if is_recording {
                String::from("Нажмите...")
            } else if let Some(binding) = self.settings.quick_add_hotkey {
                binding.display_label()
            } else {
                String::from("Нет")
            };

            let info_a = ease_out_cubic(self.hotkey_info_anim) * popup_alpha;
            let info_badge = AnimatedTooltip::new(
                mouse_area(
                    container(
                        text("i")
                            .size(10.5)
                            .font(NUNITO_EXTRABOLD)
                            .color(styles::color_with_alpha(
                                if is_info_hovered {
                                    styles::TEXT_PRIMARY
                                } else {
                                    styles::TEXT_SECONDARY
                                },
                                popup_alpha,
                            )),
                    )
                    .width(16)
                    .height(16)
                    .align_x(iced::Alignment::Center)
                    .align_y(iced::Alignment::Center)
                    .style(styles::info_badge_circle_alpha(is_info_hovered, popup_alpha)),
                )
                .on_enter(Message::HotkeyInfoHover(Some(HotkeyAction::QuickAdd)))
                .on_exit(Message::HotkeyInfoHover(None)),
                text("Открывает окно быстрого добавления задачи поверх всех окон.")
                    .size(11.5)
                    .font(NUNITO_SEMIBOLD)
                    .color(styles::color_with_alpha(styles::TEXT_PRIMARY, info_a)),
                info_a,
                self.settings.darkness,
            )
            .gap(4.0)
            .padding(6.0)
            .max_width(236.0);

            let key_btn = button(
                container(
                    text(key_label)
                        .size(11.5)
                        .font(NUNITO_BOLD)
                        .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
                )
                .height(Length::Fill)
                .align_x(iced::Alignment::Center)
                .align_y(iced::Alignment::Center),
            )
            .height(24)
            .padding([0, 8])
            .style(styles::hotkey_field_button_alpha(is_recording, popup_alpha))
            .on_press(Message::StartRecordingHotkey(HotkeyAction::QuickAdd));

            let quick_add_row = container(
                row![
                    row![
                        text("Быстрая задача")
                            .size(12.5)
                            .font(NUNITO_SEMIBOLD)
                            .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
                        info_badge,
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                    key_btn,
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(28)
            .padding([0, 4])
            .align_y(iced::Alignment::Center);

            let mut rows = column![quick_add_row].spacing(4).width(Length::Fill);

            if let Some(err) = &self.hotkey_error {
                rows = rows.push(
                    container(
                        text(err.as_str())
                            .size(11)
                            .font(NUNITO_SEMIBOLD)
                            .color(styles::color_with_alpha(styles::DANGER, popup_alpha)),
                    )
                    .padding([0, 4]),
                );
            }

            let hotkeys_scrollable = scrollable(rows)
                .id(WidgetId::new(HOTKEYS_LIST_SCROLL_ID))
                .width(Length::Fill)
                .height(Length::Fill)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(4)
                        .scroller_width(4)
                        .margin(1.0),
                ))
                .on_scroll(Message::HotkeysScrolled)
                .style(styles::glass_scrollable);

            let list = column![
                top_bar,
                separator(),
                WheelCatcher::new(hotkeys_scrollable, Message::HotkeysWheel),
            ]
            .spacing(4)
            .width(Length::Fill)
            .height(Length::Fill);

            return container(list)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(8)
                .style(styles::glass_window_container_alpha(
                    self.settings.darkness,
                    self.settings.blur_opacity,
                    popup_alpha,
                ))
                .into();
        }

        let darkness_slider = column![
            row![
                text("Затемнение фона")
                    .size(11.5)
                    .font(NUNITO_BOLD)
                    .color(styles::color_with_alpha(styles::TEXT_SECONDARY, popup_alpha)),
                space().width(Length::Fill),
                text(format!("{}%", self.settings.darkness))
                    .size(11.5)
                    .font(NUNITO_SEMIBOLD)
                    .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha))
            ]
            .align_y(Alignment::Center),
            slider(0..=100, self.settings.darkness, Message::DarknessChanged)
                .step(1)
                .style(styles::glass_slider_alpha(popup_alpha)),
        ]
        .spacing(3)
        .padding(Padding {
            top: 2.0,
            right: 6.0,
            bottom: 2.0,
            left: 6.0,
        });

        let blur_slider = column![
            row![
                text("Размытие")
                    .size(11.5)
                    .font(NUNITO_BOLD)
                    .color(styles::color_with_alpha(styles::TEXT_SECONDARY, popup_alpha)),
                space().width(Length::Fill),
                text(format!("{}%", self.settings.blur_opacity))
                    .size(11.5)
                    .font(NUNITO_SEMIBOLD)
                    .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha))
            ]
            .align_y(Alignment::Center),
            slider(0..=100, self.settings.blur_opacity, Message::BlurOpacityChanged)
                .step(1)
                .style(styles::glass_slider_alpha(popup_alpha)),
        ]
        .spacing(3)
        .padding(Padding {
            top: 2.0,
            right: 6.0,
            bottom: 2.0,
            left: 6.0,
        });

        let update_row: Element<'_, Message> = {
            use crate::updater::UpdateState;
            let (left_text, right_el): (String, Element<'_, Message>) = match &self.update_state {
                UpdateState::Idle | UpdateState::UpToDate => (
                    format!("v{APP_VERSION}"),
                    button(
                        container(
                            text("Проверить")
                                .size(11)
                                .font(NUNITO_SEMIBOLD)
                                .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
                        )
                        .height(Length::Fill)
                        .align_x(iced::Alignment::Center)
                        .align_y(iced::Alignment::Center),
                    )
                    .height(22)
                    .padding([0, 10])
                    .style(styles::update_secondary_pill_alpha(popup_alpha))
                    .on_press(Message::CheckForUpdatesManual)
                    .into(),
                ),
                UpdateState::Checking => (
                    format!("v{APP_VERSION}"),
                    text("Проверка...")
                        .size(11)
                        .font(NUNITO_SEMIBOLD)
                        .color(styles::color_with_alpha(styles::TEXT_SECONDARY, popup_alpha))
                        .into(),
                ),
                UpdateState::Available(info) => (
                    format!("v{APP_VERSION} -> v{}", info.version),
                    button(
                        container(
                            text("Обновить")
                                .size(11)
                                .font(NUNITO_BOLD)
                                .color(iced::Color::from_rgba(0.07, 0.07, 0.08, popup_alpha)),
                        )
                        .height(Length::Fill)
                        .align_x(iced::Alignment::Center)
                        .align_y(iced::Alignment::Center),
                    )
                    .height(22)
                    .padding([0, 10])
                    .style(styles::update_primary_pill_alpha(popup_alpha))
                    .on_press(Message::StartUpdateInstall)
                    .into(),
                ),
                UpdateState::Downloading { percent, .. } => (
                    String::from("Скачивание..."),
                    text(format!("{percent}%"))
                        .size(11)
                        .font(NUNITO_BOLD)
                        .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha))
                        .into(),
                ),
                UpdateState::Installing => (
                    String::from("Установка..."),
                    space().width(0).height(0).into(),
                ),
                UpdateState::Error(_) => (
                    String::from("Ошибка"),
                    button(
                        container(
                            text("Повторить")
                                .size(11)
                                .font(NUNITO_SEMIBOLD)
                                .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
                        )
                        .height(Length::Fill)
                        .align_x(iced::Alignment::Center)
                        .align_y(iced::Alignment::Center),
                    )
                    .height(22)
                    .padding([0, 10])
                    .style(styles::update_secondary_pill_alpha(popup_alpha))
                    .on_press(Message::CheckForUpdatesManual)
                    .into(),
                ),
            };
            container(
                row![
                    text(left_text)
                        .size(11.5)
                        .font(NUNITO_SEMIBOLD)
                        .color(styles::color_with_alpha(styles::TEXT_SECONDARY, popup_alpha))
                        .width(Length::Fill),
                    right_el,
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(28)
            .padding([0, 6])
            .align_y(iced::Alignment::Center)
            .into()
        };

        let hotkeys_item = menu_item(
            "Горячие клавиши",
            None,
            false,
            Message::OpenHotkeysSettings,
        );

        let list = column![
            menu_item(
                "Автозапуск при старте Windows",
                Some(self.autostart_enabled),
                false,
                Message::ToggleAutostart,
            ),
            menu_item(
                "Сбросить размер и позицию",
                None,
                false,
                Message::ResetBounds,
            ),
            separator(),
            darkness_slider,
            blur_slider,
            separator(),
            hotkeys_item,
            separator(),
            update_row,
            separator(),
            menu_item("Выход", None, true, Message::QuitApp),
        ]
        .spacing(2)
        .width(Length::Fill);

        container(list)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(6)
            .style(styles::glass_window_container_alpha(
                self.settings.darkness,
                self.settings.blur_opacity,
                popup_alpha,
            ))
            .into()
    }

    pub(crate) fn view_quick_add_window(&self) -> Element<'_, Message> {
        let popup_alpha = self.popup_alpha(self.quick_add_window_id);
        let input_lh = iced::widget::text::LineHeight::Absolute(iced::Pixels(18.0));
        let box_h = self.quick_add_input_box_height();

        let editor = text_editor(&self.quick_add_content)
            .id(WidgetId::new(QUICK_ADD_INPUT_ID))
            .placeholder("Новая задача...")
            .on_action(Message::QuickAddEditorAction)
            .key_binding(editor_key_binding(Message::QuickAddSubmit))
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
            .style(styles::transparent_text_editor_alpha(popup_alpha));

        let scrollbar_cfg = if popup_alpha < 0.999 {
            scrollable::Scrollbar::new().width(0).scroller_width(0)
        } else {
            scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .margin(1.0)
        };

        let input_scroll = scrollable(editor)
            .id(WidgetId::new(QUICK_ADD_INPUT_SCROLL_ID))
            .width(Length::Fill)
            .height(Length::Fill)
            .direction(scrollable::Direction::Vertical(scrollbar_cfg))
            .on_scroll(Message::QuickAddScrolled)
            .style(styles::glass_scrollable);

        let editor_with_scroll: Element<'_, Message> =
            WheelCatcher::new(input_scroll, Message::QuickAddWheel).into();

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
            .style(styles::glass_input_box(popup_alpha));

        let confirm_btn = button(
            container(
                text("+")
                    .size(18)
                    .color(Color::from_rgba(1.0, 1.0, 1.0, popup_alpha)),
            )
            .align_x(iced::Alignment::Center)
            .align_y(iced::Alignment::Center)
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(32)
        .height(32)
        .padding(0)
        .style(styles::icon_button_active_alpha(popup_alpha))
        .on_press(Message::QuickAddSubmit);

        let selected_folder_name = self
            .quick_add_target_folder_id
            .as_ref()
            .and_then(|fid| self.folders.iter().find(|f| &f.id == fid))
            .map(|f| f.name.clone())
            .unwrap_or_else(|| String::from("Без проекта"));
        let folder_selected = self.quick_add_target_folder_id.is_some();

        let max_chip_w = (QUICK_ADD_WIDTH - 24.0).max(100.0);
        let max_chip_text_w = (max_chip_w - 32.0).max(40.0);
        let chip_row = row![
            iced_image(icon_folder(folder_selected))
                .width(13)
                .height(13)
                .opacity(popup_alpha),
            container(EllipsisTextWidget {
                text: selected_folder_name,
                size: 12.0,
                font: NUNITO_SEMIBOLD,
                color: Color {
                    a: if folder_selected {
                        styles::TEXT_PRIMARY.a * popup_alpha
                    } else {
                        styles::TEXT_SECONDARY.a * popup_alpha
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
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Shrink);

        let picker_open_here = self.inline_picker_window_id.is_some()
            && self.inline_picker_anchor == InlinePickerAnchor::QuickAdd;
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
                picker_open_here || folder_selected,
                popup_alpha,
            ))
            .on_press(Message::ToggleQuickAddProjectPicker),
        )
        .max_width(max_chip_w);

        let content = column![
            row![input_box, confirm_btn]
                .spacing(6)
                .align_y(Alignment::Start)
                .width(Length::Fill),
            project_chip,
        ]
        .spacing(6)
        .width(Length::Fill);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(12)
            .style(styles::glass_window_container_alpha(
                self.settings.darkness,
                self.settings.blur_opacity,
                popup_alpha,
            ))
            .into()
    }


    pub(crate) fn view_item_context_menu(&self) -> Element<'_, Message> {
        let popup_alpha = self.popup_alpha(self.ctx_menu_window_id);
        let mut items = column![].spacing(2).width(Length::Fill);
        match &self.ctx_menu_target {
            Some(ContextTarget::Task(_)) => {
                items = items.push(
                    button(
                        text("Редактировать запись")
                            .size(12)
                            .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
                    )
                    .width(Length::Fill)
                    .padding([6, 8])
                    .style(styles::menu_item_button_alpha(popup_alpha))
                    .on_press(Message::CtxEditTask),
                );
                items = items.push(
                    button(
                        text("Переместить в проект")
                            .size(12)
                            .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
                    )
                    .width(Length::Fill)
                    .padding([6, 8])
                    .style(styles::menu_item_button_alpha(popup_alpha))
                    .on_press(Message::CtxMoveTaskToProject),
                );
                items = items.push(
                    container(space().width(Length::Fill).height(SEPARATOR_HEIGHT))
                        .width(Length::Fill)
                        .height(SEPARATOR_HEIGHT)
                        .style(styles::menu_separator_alpha(popup_alpha)),
                );
                items = items.push(
                    button(text("Удалить").size(12))
                        .width(Length::Fill)
                        .padding([6, 8])
                        .style(styles::menu_item_danger_alpha(popup_alpha))
                        .on_press(Message::CtxDeleteTask),
                );
            }
            Some(ContextTarget::Folder(_)) => {
                items = items.push(
                    button(
                        text("Редактировать название")
                            .size(12)
                            .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
                    )
                    .width(Length::Fill)
                    .padding([6, 8])
                    .style(styles::menu_item_button_alpha(popup_alpha))
                    .on_press(Message::CtxRenameFolder),
                );
                items = items.push(
                    container(space().width(Length::Fill).height(SEPARATOR_HEIGHT))
                        .width(Length::Fill)
                        .height(SEPARATOR_HEIGHT)
                        .style(styles::menu_separator_alpha(popup_alpha)),
                );
                items = items.push(
                    button(text("Удалить").size(12))
                        .width(Length::Fill)
                        .padding([6, 8])
                        .style(styles::menu_item_danger_alpha(popup_alpha))
                        .on_press(Message::CtxDeleteFolder),
                );
            }
            None => {}
        }

        container(items)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(6)
            .style(styles::glass_window_container_alpha(
                self.settings.darkness,
                self.settings.blur_opacity,
                popup_alpha,
            ))
            .into()
    }

    pub(crate) fn view_project_picker(&self) -> Element<'_, Message> {
        let popup_alpha = self.popup_alpha(self.project_picker_window_id);
        let selected_fid: Option<String> = match &self.project_picker_mode {
            Some(ProjectPickerMode::MoveTask(tid)) => self
                .tasks
                .iter()
                .find(|t| &t.id == tid)
                .and_then(|t| t.folder_id.clone()),
            None => None,
        };

        let mut list_col = column![].spacing(4).width(Length::Fill);

        let root_selected = selected_fid.is_none();
        let root_btn = button(
            text("Без проекта")
                .size(12)
                .font(NUNITO_SEMIBOLD)
                .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
        )
        .width(Length::Fill)
        .padding([6, 8])
        .style(move |theme, status| {
            if root_selected {
                styles::menu_item_selected_alpha(popup_alpha)(theme, status)
            } else {
                styles::menu_item_button_alpha(popup_alpha)(theme, status)
            }
        })
        .on_press(Message::SelectProject(None));
        list_col = list_col.push(root_btn);

        for folder in &self.folders {
            let is_selected = selected_fid.as_deref() == Some(folder.id.as_str());
            let f_btn = button(
                row![
                    iced_image(icon_folder(is_selected))
                        .width(13)
                        .height(13)
                        .opacity(popup_alpha),
                    EllipsisTextWidget {
                        text: folder.name.clone(),
                        size: 12.0,
                        font: NUNITO_SEMIBOLD,
                        color: styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha),
                        shrink: false,
                    },
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .width(Length::Fill)
            .padding([6, 8])
            .style(move |theme, status| {
                if is_selected {
                    styles::menu_item_selected_alpha(popup_alpha)(theme, status)
                } else {
                    styles::menu_item_button_alpha(popup_alpha)(theme, status)
                }
            })
            .on_press(Message::SelectProject(Some(folder.id.clone())));
            list_col = list_col.push(f_btn);
        }

        let picker_scroll = scrollable(
            container(list_col)
                .width(Length::Fill)
                .padding(Padding {
                    top: 2.0,
                    right: 6.0,
                    bottom: 2.0,
                    left: 0.0,
                }),
        )
        .id(WidgetId::new(PICKER_LIST_SCROLL_ID))
        .width(Length::Fill)
        .height(Length::Fill)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .margin(1.0),
        ))
        .on_scroll(Message::ProjectPickerScrolled)
        .style(styles::glass_scrollable);

        let bottom_el: Element<'_, Message> = if self.picker_creating_new {
            row![
                text_input("Название...", &self.picker_new_name)
                    .id(WidgetId::new(PICKER_NEW_INPUT_ID))
                    .on_input(Message::NewProjectNameChanged)
                    .on_submit(Message::CreateNewProjectInPicker)
                    .size(12)
                    .padding(Padding {
                        top: 5.0,
                        right: 6.0,
                        bottom: 3.0,
                        left: 6.0,
                    })
                    .width(Length::Fill)
                    .style(styles::glass_text_input_alpha(popup_alpha)),
                button(
                    container(
                        text("OK")
                            .size(11)
                            .font(NUNITO_EXTRABOLD)
                            .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
                    )
                    .align_x(iced::Alignment::Center)
                    .align_y(iced::Alignment::Center),
                )
                .padding([4, 8])
                .style(styles::icon_button_active_alpha(popup_alpha))
                .on_press(Message::CreateNewProjectInPicker),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .into()
        } else {
            button(
                text("Новый проект")
                    .size(12)
                    .font(NUNITO_BOLD)
                    .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
            )
            .width(Length::Fill)
            .padding([6, 8])
            .style(styles::menu_item_button_alpha(popup_alpha))
            .on_press(Message::StartNewProjectInPicker)
            .into()
        };

        let header = text("Выберите проект")
            .size(12)
            .font(NUNITO_BOLD)
            .color(styles::color_with_alpha(styles::TEXT_SECONDARY, popup_alpha));

        let sep = container(space().width(Length::Fill).height(SEPARATOR_HEIGHT))
            .width(Length::Fill)
            .height(SEPARATOR_HEIGHT)
            .style(styles::menu_separator_alpha(popup_alpha));

        container(
            column![
                header,
                WheelCatcher::new(picker_scroll, Message::ProjectPickerWheel),
                sep,
                bottom_el,
            ]
            .spacing(6),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(8)
        .style(styles::glass_window_container_alpha(
            self.settings.darkness,
            self.settings.blur_opacity,
            popup_alpha,
        ))
        .into()
    }

    pub(crate) fn view_inline_project_picker_window(&self) -> Element<'_, Message> {
        let popup_alpha = self.popup_alpha(self.inline_picker_window_id);

        let search_input = text_input("Поиск проектов...", &self.inline_picker_search)
            .id(WidgetId::new(INLINE_PICKER_SEARCH_ID))
            .on_input(Message::InlinePickerSearchChanged)
            .size(12)
            .padding(Padding {
                top: 5.0,
                right: 8.0,
                bottom: 3.0,
                left: 8.0,
            })
            .width(Length::Fill)
            .style(styles::glass_text_input_alpha(popup_alpha));

        let filtered = filter_folders_by_query(&self.folders, &self.inline_picker_search);
        let mut projects_col = column![].spacing(2).width(Length::Fill);
        if filtered.is_empty() {
            projects_col = projects_col.push(
                container(
                    text("Проекты не найдены")
                        .size(12)
                        .color(styles::color_with_alpha(styles::TEXT_MUTED, popup_alpha)),
                )
                .padding([4, 8]),
            );
        } else {
            for folder in filtered {
                let is_selected =
                    self.input_target_folder_id.as_deref() == Some(folder.id.as_str());
                let mut row_items = row![
                    iced_image(icon_folder(is_selected))
                        .width(13)
                        .height(13)
                        .opacity(popup_alpha),
                    EllipsisTextWidget {
                        text: folder.name.clone(),
                        size: 12.0,
                        font: if is_selected {
                            NUNITO_BOLD
                        } else {
                            NUNITO_SEMIBOLD
                        },
                        color: styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha),
                        shrink: false,
                    },
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .width(Length::Fill);
                if is_selected {
                    row_items = row_items.push(
                        text("✓")
                            .size(12)
                            .font(NUNITO_EXTRABOLD)
                            .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
                    );
                }
                let btn = button(row_items)
                    .width(Length::Fill)
                    .padding([5, 8])
                    .style(styles::menu_item_button_alpha(popup_alpha))
                    .on_press(Message::InlinePickerSelect(Some(folder.id.clone())));
                projects_col = projects_col.push(btn);
            }
        }

        let list_scroll = scrollable(
            container(projects_col)
                .width(Length::Fill)
                .padding(Padding {
                    top: 0.0,
                    right: 6.0,
                    bottom: 0.0,
                    left: 0.0,
                }),
        )
        .id(WidgetId::new(INLINE_PICKER_SCROLL_ID))
        .width(Length::Fill)
        .height(Length::Fill)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .margin(1.0),
        ))
        .on_scroll(Message::InlinePickerScrolled)
        .style(styles::glass_scrollable);

        let projects_list = container(WheelCatcher::new(list_scroll, Message::InlinePickerWheel))
            .width(Length::Fill)
            .height(Length::Fill);

        let is_no_project = self.input_target_folder_id.is_none();
        let mut no_proj_row = row![
            iced_image(icon_folder(false))
                .width(13)
                .height(13)
                .opacity(popup_alpha),
            text("Без проекта")
                .size(12)
                .font(if is_no_project {
                    NUNITO_BOLD
                } else {
                    NUNITO_SEMIBOLD
                })
                .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha))
                .width(Length::Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill);
        if is_no_project {
            no_proj_row = no_proj_row.push(
                text("✓")
                    .size(12)
                    .font(NUNITO_EXTRABOLD)
                    .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
            );
        }
        let no_proj_btn = button(no_proj_row)
            .width(Length::Fill)
            .padding([5, 8])
            .style(styles::menu_item_button_alpha(popup_alpha))
            .on_press(Message::InlinePickerSelect(None));

        let new_project_el: Element<'_, Message> = if self.inline_picker_creating_new {
            row![
                text_input("Название...", &self.inline_picker_new_name)
                    .id(WidgetId::new(INLINE_PICKER_NEW_INPUT_ID))
                    .on_input(Message::InlinePickerNewNameChanged)
                    .on_submit(Message::InlinePickerCreateNew)
                    .size(12)
                    .padding(Padding {
                        top: 5.0,
                        right: 6.0,
                        bottom: 3.0,
                        left: 6.0,
                    })
                    .width(Length::Fill)
                    .style(styles::glass_text_input_alpha(popup_alpha)),
                button(
                    container(
                        text("✓")
                            .size(12)
                            .font(NUNITO_EXTRABOLD)
                            .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
                    )
                    .align_x(iced::Alignment::Center)
                    .align_y(iced::Alignment::Center),
                )
                .padding([5, 10])
                .style(styles::icon_button_active_alpha(popup_alpha))
                .on_press(Message::InlinePickerCreateNew),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .into()
        } else {
            button(
                row![
                    text("+")
                        .size(13)
                        .font(NUNITO_BOLD)
                        .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
                    text("Новый проект")
                        .size(12)
                        .font(NUNITO_BOLD)
                        .color(styles::color_with_alpha(styles::TEXT_PRIMARY, popup_alpha)),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .width(Length::Fill)
            .padding([6, 8])
            .style(styles::new_project_accent_button_alpha(popup_alpha))
            .on_press(Message::InlinePickerStartNew)
            .into()
        };

        let sep = || {
            container(space().width(Length::Fill).height(SEPARATOR_HEIGHT))
                .width(Length::Fill)
                .height(SEPARATOR_HEIGHT)
                .style(styles::menu_separator_alpha(popup_alpha))
        };

        container(
            column![
                search_input,
                projects_list,
                sep(),
                no_proj_btn,
                sep(),
                new_project_el,
            ]
            .spacing(4)
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(8)
        .style(styles::glass_window_container_alpha(
            self.settings.darkness,
            self.settings.blur_opacity,
            popup_alpha,
        ))
        .into()
    }

}
