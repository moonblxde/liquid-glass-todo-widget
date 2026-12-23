use std::cell::RefCell;
use std::collections::HashMap;

use iced::mouse;
use iced::widget::operation;
use iced::widget::{canvas, scrollable, Id as WidgetId};
use iced::{Color, Element, Length, Point, Size, Task, Theme, Vector};

use crate::app::Message;
use crate::constants::*;
use crate::icons::*;
use crate::models::DragKind;
use crate::styles;

#[derive(Default)]
struct DragLayoutMetrics {
    main_viewport: Option<iced::Rectangle>,
    folder_viewport: Option<iced::Rectangle>,
    item_heights: HashMap<String, f32>,
}

thread_local! {
    static DRAG_METRICS: RefCell<DragLayoutMetrics> = RefCell::new(DragLayoutMetrics::default());
}

pub(crate) fn get_drag_viewport(is_main: bool) -> Option<iced::Rectangle> {
    DRAG_METRICS.with(|cell| {
        let m = cell.borrow();
        if is_main {
            m.main_viewport
        } else {
            m.folder_viewport
        }
    })
}

pub(crate) fn get_recorded_height(key: &str, fallback: f32) -> f32 {
    DRAG_METRICS.with(|cell| cell.borrow().item_heights.get(key).copied().unwrap_or(fallback))
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct UndoRingCanvas {
    pub(crate) progress: f32,
    pub(crate) alpha: f32,
}

impl canvas::Program<Message> for UndoRingCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry<iced::Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), Color::TRANSPARENT);
        let center = iced::Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let radius = (bounds.width.min(bounds.height) / 2.0 - 3.0).max(4.0);
        let a = self.alpha.clamp(0.0, 1.0);

        let track = canvas::Path::circle(center, radius);
        frame.stroke(
            &track,
            canvas::Stroke::default()
                .with_width(2.0)
                .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.16 * a)),
        );

        let p = self.progress.clamp(0.0, 1.0);
        if p > 0.005 {
            let start = -std::f32::consts::FRAC_PI_2;
            let end = start + std::f32::consts::TAU * p;
            let arc = canvas::Path::new(|b| {
                b.arc(canvas::path::Arc {
                    center,
                    radius,
                    start_angle: iced::Radians(start),
                    end_angle: iced::Radians(end),
                });
            });
            frame.stroke(
                &arc,
                canvas::Stroke::default()
                    .with_width(2.0)
                    .with_line_cap(canvas::LineCap::Round)
                    .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.90 * a)),
            );
        }

        vec![frame.into_geometry()]
    }
}


#[derive(Default)]
pub(crate) struct SmoothScrollState {
    pub(crate) current_y: f32,
    pub(crate) target_y: f32,
    pub(crate) velocity_y: f32,
    pub(crate) max_y: f32,
    pub(crate) viewport_height: f32,
    pub(crate) animating: bool,
}

impl SmoothScrollState {
    pub(crate) fn on_wheel(&mut self, delta_px: f32, layout_max_y: f32) {
        self.max_y = layout_max_y.max(0.0);
        if self.max_y <= 0.0 {
            self.current_y = 0.0;
            self.target_y = 0.0;
            self.velocity_y = 0.0;
            self.animating = false;
            return;
        }
        self.target_y = (self.target_y - delta_px).clamp(0.0, self.max_y);
        self.animating =
            (self.target_y - self.current_y).abs() > 0.2 || self.velocity_y.abs() > 1.0;
    }

    pub(crate) fn on_scrolled(&mut self, viewport: scrollable::Viewport) {
        self.viewport_height = viewport.bounds().height;
        self.max_y = (viewport.content_bounds().height - viewport.bounds().height).max(0.0);
        let actual = viewport.absolute_offset().y;
        if !self.animating {
            self.current_y = actual;
            self.target_y = actual.clamp(0.0, self.max_y);
            self.velocity_y = 0.0;
        } else {
            self.target_y = self.target_y.clamp(0.0, self.max_y);
        }
    }

    pub(crate) fn tick(&mut self, dt: f32, id: &'static str) -> Task<Message> {
        if !self.animating {
            return Task::none();
        }
        const SMOOTH_TIME: f32 = 0.085;
        let dt = dt.clamp(0.001, 0.05);
        let omega = 2.0 / SMOOTH_TIME;
        let x = omega * dt;
        let exp = 1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x);
        let change = self.current_y - self.target_y;
        let temp = (self.velocity_y + omega * change) * dt;
        self.velocity_y = (self.velocity_y - omega * temp) * exp;
        let mut next_y = self.target_y + (change + temp) * exp;

        if next_y <= 0.0 {
            next_y = 0.0;
            if self.target_y <= 0.0 {
                self.velocity_y = 0.0;
            }
        } else if next_y >= self.max_y {
            next_y = self.max_y;
            if self.target_y >= self.max_y {
                self.velocity_y = 0.0;
            }
        }

        self.current_y = next_y;
        let diff = self.target_y - self.current_y;
        if diff.abs() < 0.2 && self.velocity_y.abs() < 1.5 {
            self.current_y = self.target_y;
            self.velocity_y = 0.0;
            self.animating = false;
        }

        operation::scroll_to(
            WidgetId::new(id),
            scrollable::AbsoluteOffset {
                x: 0.0,
                y: self.current_y,
            },
        )
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

pub(crate) struct WheelCatcher<'a, Message> {
    content: Element<'a, Message>,
    on_wheel: Box<dyn Fn(f32, f32) -> Message + 'a>,
}

impl<'a, Message> WheelCatcher<'a, Message> {
    pub(crate) fn new(
        content: impl Into<Element<'a, Message>>,
        on_wheel: impl Fn(f32, f32) -> Message + 'a,
    ) -> Self {
        Self {
            content: content.into(),
            on_wheel: Box::new(on_wheel),
        }
    }
}

impl<'a, Message> iced::advanced::Widget<Message, Theme, iced::Renderer>
    for WheelCatcher<'a, Message>
{
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        vec![iced::advanced::widget::Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        renderer: &iced::Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        event: &iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &iced::Rectangle,
    ) {
        if let iced::Event::Mouse(mouse::Event::WheelScrolled { delta }) = event {
            if cursor.is_over(layout.bounds()) {
                let viewport_h = layout.bounds().height;
                let content_h = layout
                    .children()
                    .next()
                    .map(|c| c.bounds().height)
                    .unwrap_or(0.0);
                let max_y = (content_h - viewport_h).max(0.0);
                if max_y > 0.5 {
                    let delta_px = match *delta {
                        mouse::ScrollDelta::Lines { y, .. } => y * 54.0,
                        mouse::ScrollDelta::Pixels { y, .. } => y,
                    };
                    if delta_px.abs() > 0.01 {
                        shell.publish((self.on_wheel)(delta_px, max_y));
                        shell.capture_event();
                        return;
                    }
                }
            }
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
        renderer: &iced::Renderer,
    ) -> iced::advanced::mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &iced::Rectangle,
        translation: iced::Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

impl<'a, Message: 'a> From<WheelCatcher<'a, Message>> for Element<'a, Message> {
    fn from(w: WheelCatcher<'a, Message>) -> Self {
        Element::new(w)
    }
}

pub(crate) struct TaskBodyState {
    pub(crate) cached_text: String,
    pub(crate) cached_width: f32,
    pub(crate) cached_completed: bool,
    pub(crate) is_overflow: bool,
    pub(crate) display_text: String,
    pub(crate) paragraph: <iced::Renderer as iced::advanced::text::Renderer>::Paragraph,
    pub(crate) previous_click: Option<iced::advanced::mouse::Click>,
    pub(crate) press_origin: Option<Point>,
    pub(crate) is_hovered: bool,
}

impl Default for TaskBodyState {
    fn default() -> Self {
        Self {
            cached_text: String::new(),
            cached_width: -1.0,
            cached_completed: false,
            is_overflow: false,
            display_text: String::new(),
            paragraph: Default::default(),
            previous_click: None,
            press_origin: None,
            is_hovered: false,
        }
    }
}

pub(crate) struct TaskBodyWidget {
    pub(crate) task_id: String,
    pub(crate) text: String,
    pub(crate) completed: bool,
    pub(crate) appear_alpha: f32,
    pub(crate) drag_active: bool,
}

impl TaskBodyWidget {
    const CHEVRON_RESERVED_W: f32 = 24.0;
    const CHEVRON_W: f32 = 17.0;
    const CHEVRON_H: f32 = 22.0;

    fn build_paragraph(
        content: &str,
        width: f32,
        completed: bool,
    ) -> <iced::Renderer as iced::advanced::text::Renderer>::Paragraph {
        use iced::advanced::text::{Alignment as TextAlign, Paragraph as _, Span, Text};
        let col = if completed {
            styles::TEXT_COMPLETED
        } else {
            styles::TEXT_PRIMARY
        };
        let spans: [Span<'_, ()>; 1] = [Span::new(content)
            .font(NUNITO_SEMIBOLD)
            .color(col)];
        <iced::Renderer as iced::advanced::text::Renderer>::Paragraph::with_spans(Text {
            content: spans.as_slice(),
            bounds: Size::new(width.max(30.0), f32::INFINITY),
            size: 14.0.into(),
            line_height: iced::widget::text::LineHeight::default(),
            font: NUNITO_SEMIBOLD,
            align_x: TextAlign::Left,
            align_y: iced::alignment::Vertical::Top,
            shaping: iced::widget::text::Shaping::Auto,
            wrapping: iced::widget::text::Wrapping::WordOrGlyph,
        })
    }

    fn recompute_if_needed(&self, state: &mut TaskBodyState, avail_w: f32) {
        use iced::advanced::text::Paragraph as _;
        if state.cached_text == self.text
            && (state.cached_width - avail_w).abs() < 0.5
            && state.cached_completed == self.completed
        {
            return;
        }

        let line_h = iced::widget::text::LineHeight::default()
            .to_absolute(iced::Pixels(14.0))
            .0;
        let max_two_lines_h = line_h * 2.15;

        let full_p = Self::build_paragraph(&self.text, avail_w, self.completed);
        let is_overflow = full_p.min_bounds().height > max_two_lines_h;

        let (display_text, final_p) = if !is_overflow {
            (self.text.clone(), full_p)
        } else {
            let text_w = (avail_w - Self::CHEVRON_RESERVED_W).max(40.0);
            let char_offsets: Vec<usize> = self
                .text
                .char_indices()
                .map(|(i, _)| i)
                .chain(std::iter::once(self.text.len()))
                .collect();

            let mut lo = 0usize;
            let mut hi = char_offsets.len().saturating_sub(1);
            let mut best = 0usize;
            while lo <= hi {
                let mid = (lo + hi) / 2;
                let prefix = self.text[..char_offsets[mid]].trim_end();
                let candidate = if prefix.is_empty() {
                    "...".to_string()
                } else {
                    format!("{}...", prefix)
                };
                let p = Self::build_paragraph(&candidate, text_w, self.completed);
                if p.min_bounds().height <= max_two_lines_h {
                    best = mid;
                    lo = mid + 1;
                } else if mid == 0 {
                    break;
                } else {
                    hi = mid - 1;
                }
            }
            let prefix = self.text[..char_offsets[best]].trim_end();
            let truncated = if prefix.is_empty() {
                "...".to_string()
            } else {
                format!("{}...", prefix)
            };
            let p = Self::build_paragraph(&truncated, text_w, self.completed);
            (truncated, p)
        };

        state.cached_text = self.text.clone();
        state.cached_width = avail_w;
        state.cached_completed = self.completed;
        state.is_overflow = is_overflow;
        state.display_text = display_text;
        state.paragraph = final_p;
    }
}

impl iced::advanced::Widget<Message, Theme, iced::Renderer> for TaskBodyWidget {
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<TaskBodyState>()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(TaskBodyState::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        _renderer: &iced::Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        use iced::advanced::text::Paragraph as _;
        let state = tree.state.downcast_mut::<TaskBodyState>();
        let pad_x = 4.0;
        let pad_y = 4.0;
        let max_w = limits.max().width.max(40.0);
        let inner_w = (max_w - pad_x).max(30.0);

        self.recompute_if_needed(state, inner_w);
        let text_h = state.paragraph.min_bounds().height;
        let min_h = if state.is_overflow {
            Self::CHEVRON_H
        } else {
            18.0
        };
        let total_h = (text_h + pad_y).max(min_h + pad_y);
        iced::advanced::layout::Node::new(Size::new(max_w, total_h))
    }

    fn update(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        event: &iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        _viewport: &iced::Rectangle,
    ) {
        let state = tree.state.downcast_mut::<TaskBodyState>();
        let bounds = layout.bounds();
        let hovered_now = cursor.is_over(bounds);
        if state.is_hovered != hovered_now {
            state.is_hovered = hovered_now;
            if state.is_overflow {
                shell.request_redraw();
            }
        }

        if self.drag_active {
            state.press_origin = None;
            return;
        }

        if let iced::Event::Mouse(mouse::Event::CursorMoved { .. }) = event {
            if let (Some(origin), Some(pos)) = (state.press_origin, cursor.position()) {
                if pos.distance(origin) >= 6.0 {
                    state.press_origin = None;
                }
            }
            return;
        }

        if let iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            if hovered_now {
                if let Some(pos) = cursor.position() {
                    state.press_origin = Some(pos);
                }
            }
            return;
        }

        if let iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) = event {
            if let Some(origin) = state.press_origin.take() {
                if hovered_now {
                    if let Some(pos) = cursor.position() {
                        if pos.distance(origin) < 6.0 {
                            let click = iced::advanced::mouse::Click::new(
                                pos,
                                mouse::Button::Left,
                                state.previous_click,
                            );
                            let is_double =
                                click.kind() == iced::advanced::mouse::click::Kind::Double;
                            state.previous_click = Some(click);

                            if is_double {
                                shell.publish(Message::TaskDoubleClick(
                                    self.task_id.clone(),
                                    state.is_overflow,
                                ));
                            } else if state.is_overflow {
                                shell.publish(Message::TaskSingleClick(self.task_id.clone()));
                            } else {
                                shell.publish(Message::ClickOutsideEdit);
                            }
                            shell.capture_event();
                        }
                    }
                }
            }
        }
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut iced::Renderer,
        _theme: &Theme,
        _style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        _cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        use iced::advanced::image::Renderer as _;
        use iced::advanced::text::Renderer as _;

        let bounds = layout.bounds();
        if !bounds.intersects(viewport) {
            return;
        }

        let state = tree.state.downcast_ref::<TaskBodyState>();
        let text_pos = Point::new(bounds.x + 2.0, bounds.y + 2.0);
        let base_color = if self.completed {
            styles::TEXT_COMPLETED
        } else {
            styles::TEXT_PRIMARY
        };
        let txt_color = Color {
            a: base_color.a * self.appear_alpha,
            ..base_color
        };

        renderer.fill_paragraph(&state.paragraph, text_pos, txt_color, *viewport);

        if state.is_overflow {
            let badge_x = bounds.x + bounds.width - Self::CHEVRON_W - 1.0;
            let badge_y = bounds.y + (bounds.height - Self::CHEVRON_H) * 0.5;
            let icon_size = 11.0;
            let icon_rect = iced::Rectangle::new(
                Point::new(
                    badge_x + (Self::CHEVRON_W - icon_size) * 0.5,
                    badge_y + (Self::CHEVRON_H - icon_size) * 0.5,
                ),
                Size::new(icon_size, icon_size),
            );
            renderer.draw_image(
                iced::advanced::image::Image::new(icon_chevron()),
                icon_rect,
                *viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        _viewport: &iced::Rectangle,
        _renderer: &iced::Renderer,
    ) -> iced::advanced::mouse::Interaction {
        let state = tree.state.downcast_ref::<TaskBodyState>();
        if state.is_overflow && cursor.is_over(layout.bounds()) {
            iced::advanced::mouse::Interaction::Pointer
        } else {
            iced::advanced::mouse::Interaction::None
        }
    }
}

impl<'a> From<TaskBodyWidget> for Element<'a, Message> {
    fn from(w: TaskBodyWidget) -> Self {
        Element::new(w)
    }
}

pub(crate) struct HeightProbe<'a, Message> {
    metric_key: String,
    content: Element<'a, Message>,
}

impl<'a, Message> HeightProbe<'a, Message> {
    pub(crate) fn new(metric_key: impl Into<String>, content: impl Into<Element<'a, Message>>) -> Self {
        Self {
            metric_key: metric_key.into(),
            content: content.into(),
        }
    }
}

impl<'a, Message> iced::advanced::Widget<Message, Theme, iced::Renderer>
    for HeightProbe<'a, Message>
{
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        vec![iced::advanced::widget::Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        renderer: &iced::Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        let node = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let h = node.size().height;
        DRAG_METRICS.with(|cell| {
            cell.borrow_mut().item_heights.insert(self.metric_key.clone(), h);
        });
        node
    }

    fn operate(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        event: &iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &iced::Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
        renderer: &iced::Renderer,
    ) -> iced::advanced::mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &iced::Rectangle,
        translation: Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

impl<'a, Message: 'a> From<HeightProbe<'a, Message>> for Element<'a, Message> {
    fn from(w: HeightProbe<'a, Message>) -> Self {
        Element::new(w)
    }
}

#[derive(Default)]
struct DragItemHandleState {
    pending_press: Option<(Point, f32, f32)>,
}

pub(crate) struct DragItemHandle<'a, Message> {
    metric_key: String,
    drag_kind: DragKind,
    item_id: String,
    drag_enabled: bool,
    on_click: Option<Message>,
    on_drag_start: Box<dyn Fn(DragKind, String, Point, f32, f32) -> Message + 'a>,
    content: Element<'a, Message>,
}

impl<'a, Message> DragItemHandle<'a, Message> {
    pub(crate) fn new(
        metric_key: impl Into<String>,
        drag_kind: DragKind,
        item_id: impl Into<String>,
        drag_enabled: bool,
        on_click: Option<Message>,
        on_drag_start: impl Fn(DragKind, String, Point, f32, f32) -> Message + 'a,
        content: impl Into<Element<'a, Message>>,
    ) -> Self {
        Self {
            metric_key: metric_key.into(),
            drag_kind,
            item_id: item_id.into(),
            drag_enabled,
            on_click,
            on_drag_start: Box::new(on_drag_start),
            content: content.into(),
        }
    }
}

impl<'a, Message: Clone> iced::advanced::Widget<Message, Theme, iced::Renderer>
    for DragItemHandle<'a, Message>
{
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<DragItemHandleState>()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(DragItemHandleState::default())
    }

    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        vec![iced::advanced::widget::Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        renderer: &iced::Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        let node = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let h = node.size().height;
        DRAG_METRICS.with(|cell| {
            cell.borrow_mut().item_heights.insert(self.metric_key.clone(), h);
        });
        node
    }

    fn operate(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        event: &iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &iced::Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        let state = tree.state.downcast_mut::<DragItemHandleState>();
        let bounds = layout.bounds();

        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if self.drag_enabled && cursor.is_over(bounds) && !shell.is_event_captured() {
                    if let Some(pos) = cursor.position() {
                        let grab_y = (pos.y - bounds.y).clamp(0.0, bounds.height);
                        state.pending_press = Some((pos, grab_y, bounds.height));
                        shell.capture_event();
                    }
                }
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some((origin, grab_y, card_h)) = state.pending_press {
                    if let Some(pos) = cursor.position() {
                        if pos.distance(origin) >= 6.0 {
                            state.pending_press = None;
                            shell.publish((self.on_drag_start)(
                                self.drag_kind.clone(),
                                self.item_id.clone(),
                                pos,
                                grab_y,
                                card_h,
                            ));
                            shell.capture_event();
                        }
                    }
                }
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.pending_press.take().is_some() && !shell.is_event_captured() {
                    if let Some(click_msg) = &self.on_click {
                        if cursor.is_over(bounds) {
                            shell.publish(click_msg.clone());
                            shell.capture_event();
                        }
                    }
                }
            }
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right))
            | iced::Event::Window(iced::window::Event::Unfocused) => {
                state.pending_press = None;
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
        renderer: &iced::Renderer,
    ) -> iced::advanced::mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &iced::Rectangle,
        translation: Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

impl<'a, Message: Clone + 'a> From<DragItemHandle<'a, Message>> for Element<'a, Message> {
    fn from(w: DragItemHandle<'a, Message>) -> Self {
        Element::new(w)
    }
}

pub(crate) struct DragListViewport<'a, Message> {
    is_main: bool,
    content: Element<'a, Message>,
    floating: Option<(Element<'a, Message>, f32, f32)>,
}

impl<'a, Message> DragListViewport<'a, Message> {
    pub(crate) fn new(
        is_main: bool,
        content: impl Into<Element<'a, Message>>,
        floating: Option<(Element<'a, Message>, f32, f32)>,
    ) -> Self {
        Self {
            is_main,
            content: content.into(),
            floating,
        }
    }
}

impl<'a, Message> iced::advanced::Widget<Message, Theme, iced::Renderer>
    for DragListViewport<'a, Message>
{
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        if let Some((float_el, _, _)) = &self.floating {
            vec![
                iced::advanced::widget::Tree::new(&self.content),
                iced::advanced::widget::Tree::new(float_el),
            ]
        } else {
            vec![iced::advanced::widget::Tree::new(&self.content)]
        }
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        if let Some((float_el, _, _)) = &self.floating {
            tree.diff_children(&[&self.content, float_el]);
        } else {
            tree.diff_children(std::slice::from_ref(&self.content));
        }
    }

    fn layout(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        renderer: &iced::Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        let content_node = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let size = content_node.size();

        if let Some((float_el, _, card_h)) = &mut self.floating {
            let card_w = (size.width - 16.0).max(40.0);
            let float_limits = iced::advanced::layout::Limits::new(
                Size::new(card_w, 0.0),
                Size::new(card_w, *card_h + 8.0),
            );
            let float_node =
                float_el
                    .as_widget_mut()
                    .layout(&mut tree.children[1], renderer, &float_limits);
            iced::advanced::layout::Node::with_children(size, vec![content_node, float_node])
        } else {
            iced::advanced::layout::Node::with_children(size, vec![content_node])
        }
    }

    fn operate(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget_mut().operate(
                &mut tree.children[0],
                child_layout,
                renderer,
                operation,
            );
        }
    }

    fn update(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        event: &iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &iced::Rectangle,
    ) {
        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let bounds = layout.bounds();
        DRAG_METRICS.with(|cell| {
            let mut m = cell.borrow_mut();
            if self.is_main {
                m.main_viewport = Some(bounds);
            } else {
                m.folder_viewport = Some(bounds);
            }
        });

        let mut children = layout.children();
        if let Some(content_layout) = children.next() {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                content_layout,
                cursor,
                viewport,
            );
        }

        if let (Some((float_el, local_y, card_h)), Some(float_layout)) =
            (&self.floating, children.next())
        {
            if let Some(clipped) = bounds.intersection(viewport) {
                let max_local_y = (bounds.height - *card_h).max(0.0);
                let clamped_y = local_y.clamp(-4.0, max_local_y + 4.0);
                let offset = Vector::new(4.0, clamped_y);
                let child_viewport = iced::Rectangle::new(
                    Point::new(clipped.x - offset.x, clipped.y - offset.y),
                    clipped.size(),
                );
                renderer.with_layer(clipped, |renderer| {
                    renderer.with_translation(offset, |renderer| {
                        float_el.as_widget().draw(
                            &tree.children[1],
                            renderer,
                            theme,
                            style,
                            float_layout,
                            iced::advanced::mouse::Cursor::Unavailable,
                            &child_viewport,
                        );
                    });
                });
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
        renderer: &iced::Renderer,
    ) -> iced::advanced::mouse::Interaction {
        if self.floating.is_some() {
            return mouse::Interaction::Grabbing;
        }
        layout
            .children()
            .next()
            .map(|child_layout| {
                self.content.as_widget().mouse_interaction(
                    &tree.children[0],
                    child_layout,
                    cursor,
                    viewport,
                    renderer,
                )
            })
            .unwrap_or(mouse::Interaction::None)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &iced::Rectangle,
        translation: Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, iced::Renderer>> {
        layout.children().next().and_then(|child_layout| {
            self.content.as_widget_mut().overlay(
                &mut tree.children[0],
                child_layout,
                renderer,
                viewport,
                translation,
            )
        })
    }
}

impl<'a, Message: 'a> From<DragListViewport<'a, Message>> for Element<'a, Message> {
    fn from(w: DragListViewport<'a, Message>) -> Self {
        Element::new(w)
    }
}

fn build_single_line_paragraph(
    content: &str,
    size: f32,
    font: iced::Font,
) -> <iced::Renderer as iced::advanced::text::Renderer>::Paragraph {
    use iced::advanced::text::{Alignment as TextAlign, Paragraph as _, Text};
    <iced::Renderer as iced::advanced::text::Renderer>::Paragraph::with_text(Text {
        content,
        bounds: Size::new(f32::INFINITY, f32::INFINITY),
        size: size.into(),
        line_height: iced::widget::text::LineHeight::default(),
        font,
        align_x: TextAlign::Left,
        align_y: iced::alignment::Vertical::Top,
        shaping: iced::widget::text::Shaping::Auto,
        wrapping: iced::widget::text::Wrapping::None,
    })
}

pub(crate) fn truncate_single_line_ellipsis(
    content: &str,
    avail_w: f32,
    size: f32,
    font: iced::Font,
) -> String {
    use iced::advanced::text::Paragraph as _;
    let w = avail_w.max(16.0);
    let full = build_single_line_paragraph(content, size, font);
    if full.min_bounds().width <= w {
        return content.to_string();
    }

    let char_offsets: Vec<usize> = content
        .char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(content.len()))
        .collect();

    let mut lo = 0usize;
    let mut hi = char_offsets.len().saturating_sub(1);
    let mut best = 0usize;
    while lo <= hi {
        let mid = (lo + hi) / 2;
        let prefix = content[..char_offsets[mid]].trim_end();
        let candidate = if prefix.is_empty() {
            "...".to_string()
        } else {
            format!("{}...", prefix)
        };
        let p = build_single_line_paragraph(&candidate, size, font);
        if p.min_bounds().width <= w {
            best = mid;
            lo = mid + 1;
        } else if mid == 0 {
            break;
        } else {
            hi = mid - 1;
        }
    }

    let prefix = content[..char_offsets[best]].trim_end();
    if prefix.is_empty() {
        "...".to_string()
    } else {
        format!("{}...", prefix)
    }
}

pub(crate) struct EllipsisTextState {
    cached_text: String,
    cached_width: f32,
    cached_size: f32,
    paragraph: <iced::Renderer as iced::advanced::text::Renderer>::Paragraph,
}

impl Default for EllipsisTextState {
    fn default() -> Self {
        Self {
            cached_text: String::new(),
            cached_width: -1.0,
            cached_size: 0.0,
            paragraph: Default::default(),
        }
    }
}

pub(crate) struct EllipsisTextWidget {
    pub(crate) text: String,
    pub(crate) size: f32,
    pub(crate) font: iced::Font,
    pub(crate) color: Color,
    pub(crate) shrink: bool,
}

impl iced::advanced::Widget<Message, Theme, iced::Renderer> for EllipsisTextWidget {
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<EllipsisTextState>()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(EllipsisTextState::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(
            if self.shrink {
                Length::Shrink
            } else {
                Length::Fill
            },
            Length::Shrink,
        )
    }

    fn layout(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        _renderer: &iced::Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        use iced::advanced::text::Paragraph as _;
        let state = tree.state.downcast_mut::<EllipsisTextState>();
        let max_w = limits.max().width.max(16.0);
        if state.cached_text != self.text
            || (state.cached_width - max_w).abs() >= 0.5
            || (state.cached_size - self.size).abs() >= 0.01
        {
            let truncated = truncate_single_line_ellipsis(&self.text, max_w, self.size, self.font);
            state.paragraph = build_single_line_paragraph(&truncated, self.size, self.font);
            state.cached_text = self.text.clone();
            state.cached_width = max_w;
            state.cached_size = self.size;
        }
        let para_bounds = state.paragraph.min_bounds();
        let actual_w = if self.shrink {
            (para_bounds.width.ceil() + 1.0).min(max_w)
        } else {
            max_w
        };
        let h = para_bounds.height.max(self.size * 1.25);
        iced::advanced::layout::Node::new(Size::new(actual_w, h))
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut iced::Renderer,
        _theme: &Theme,
        _style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        _cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        use iced::advanced::text::Paragraph as _;
        use iced::advanced::text::Renderer as _;
        let bounds = layout.bounds();
        let Some(clipped) = bounds.intersection(viewport) else {
            return;
        };
        let state = tree.state.downcast_ref::<EllipsisTextState>();
        let y = bounds.y + ((bounds.height - state.paragraph.min_bounds().height) * 0.5).max(0.0);
        renderer.fill_paragraph(
            &state.paragraph,
            Point::new(bounds.x, y),
            self.color,
            clipped,
        );
    }
}

impl<'a> From<EllipsisTextWidget> for Element<'a, Message> {
    fn from(w: EllipsisTextWidget) -> Self {
        Element::new(w)
    }
}

pub(crate) struct AnimatedTooltip<'a, Message> {
    content: Element<'a, Message>,
    tooltip: Element<'a, Message>,
    alpha: f32,
    gap: f32,
    padding: f32,
    max_width: f32,
    darkness: u8,
}

impl<'a, Message> AnimatedTooltip<'a, Message> {
    pub(crate) fn new(
        content: impl Into<Element<'a, Message>>,
        tooltip: impl Into<Element<'a, Message>>,
        alpha: f32,
        darkness: u8,
    ) -> Self {
        Self {
            content: content.into(),
            tooltip: tooltip.into(),
            alpha,
            gap: 4.0,
            padding: 6.0,
            max_width: 220.0,
            darkness,
        }
    }

    pub(crate) fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub(crate) fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    pub(crate) fn max_width(mut self, max_width: f32) -> Self {
        self.max_width = max_width;
        self
    }
}

impl<'a, Message> iced::advanced::Widget<Message, Theme, iced::Renderer>
    for AnimatedTooltip<'a, Message>
{
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        vec![
            iced::advanced::widget::Tree::new(&self.content),
            iced::advanced::widget::Tree::new(&self.tooltip),
        ]
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        tree.diff_children(&[self.content.as_widget(), self.tooltip.as_widget()]);
    }

    fn layout(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        renderer: &iced::Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        event: &iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &iced::Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
        renderer: &iced::Renderer,
    ) -> iced::advanced::mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &iced::Rectangle,
        translation: Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, iced::Renderer>> {
        if self.alpha <= 0.001 {
            return self.content.as_widget_mut().overlay(
                &mut tree.children[0],
                layout,
                renderer,
                viewport,
                translation,
            );
        }
        let target_bounds = iced::Rectangle::new(
            layout.bounds().position() + translation,
            layout.bounds().size(),
        );
        Some(iced::advanced::overlay::Element::new(Box::new(
            AnimatedTooltipOverlay {
                tooltip: &mut self.tooltip,
                tree: &mut tree.children[1],
                target_bounds,
                alpha: self.alpha.clamp(0.0, 1.0),
                gap: self.gap,
                padding: self.padding,
                max_width: self.max_width,
                darkness: self.darkness,
            },
        )))
    }
}

impl<'a, Message: 'a> From<AnimatedTooltip<'a, Message>> for Element<'a, Message> {
    fn from(w: AnimatedTooltip<'a, Message>) -> Self {
        Element::new(w)
    }
}

struct AnimatedTooltipOverlay<'a, 'b, Message> {
    tooltip: &'b mut Element<'a, Message>,
    tree: &'b mut iced::advanced::widget::Tree,
    target_bounds: iced::Rectangle,
    alpha: f32,
    gap: f32,
    padding: f32,
    max_width: f32,
    darkness: u8,
}

impl<'a, 'b, Message> iced::advanced::Overlay<Message, Theme, iced::Renderer>
    for AnimatedTooltipOverlay<'a, 'b, Message>
{
    fn layout(
        &mut self,
        renderer: &iced::Renderer,
        bounds: Size,
    ) -> iced::advanced::layout::Node {
        let max_inner_w = (self.max_width - self.padding * 2.0)
            .max(40.0)
            .min((bounds.width - 12.0 - self.padding * 2.0).max(40.0));
        let max_inner_h = (bounds.height - 12.0).max(20.0);
        let text_limits =
            iced::advanced::layout::Limits::new(Size::ZERO, Size::new(max_inner_w, max_inner_h));
        let text_node = self
            .tooltip
            .as_widget_mut()
            .layout(self.tree, renderer, &text_limits);

        let box_w = text_node.size().width + self.padding * 2.0;
        let box_h = text_node.size().height + self.padding * 2.0;

        let center_x = self.target_bounds.x + self.target_bounds.width * 0.5;
        let raw_x = center_x - box_w * 0.5;
        let x = raw_x.clamp(6.0, (bounds.width - box_w - 6.0).max(6.0));

        let below_y = self.target_bounds.y + self.target_bounds.height + self.gap;
        let above_y = self.target_bounds.y - self.gap - box_h;
        let slide = (1.0 - self.alpha) * 4.0;
        let y = if below_y + box_h <= bounds.height - 4.0 {
            below_y - slide
        } else if above_y >= 4.0 {
            above_y + slide
        } else {
            below_y.clamp(4.0, (bounds.height - box_h - 4.0).max(4.0)) - slide
        };

        iced::advanced::layout::Node::with_children(
            Size::new(box_w, box_h),
            vec![text_node.move_to(Point::new(self.padding, self.padding))],
        )
        .move_to(Point::new(x.round(), y.round()))
    }

    fn draw(
        &self,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
    ) {
        use iced::advanced::Renderer as _;

        let bounds = layout.bounds();
        let (bg_color, border_color) = styles::glass_tooltip_colors(self.darkness, self.alpha);
        renderer.fill_quad(
            iced::advanced::renderer::Quad {
                bounds,
                border: iced::Border {
                    color: border_color,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..iced::advanced::renderer::Quad::default()
            },
            iced::Background::Color(bg_color),
        );

        if let Some(child_layout) = layout.children().next() {
            self.tooltip.as_widget().draw(
                self.tree,
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                &bounds,
            );
        }
    }
}

