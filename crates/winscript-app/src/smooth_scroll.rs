use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{mouse, window, Element, Event, Length, Rectangle, Size, Vector};
use std::time::Instant;

/// Widget-local 160 Hz smooth wheel-scroll wrapper around `iced::widget::Scrollable`.
///
/// Intercepts coarse Windows mouse-wheel `LineDelta` jumps and interpolates them into
/// smooth `ScrollDelta::Pixels` steps on `RedrawRequested` without rebuilding `App::view()`.
/// Precision touchpad `PixelDelta` events and scrollbar drags pass straight through.
pub struct SmoothScroll<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
}

#[derive(Debug, Default)]
struct State {
    pending_x: f32,
    pending_y: f32,
    last_frame: Option<Instant>,
}

pub fn smooth_scroll<'a, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
) -> SmoothScroll<'a, Message, Theme, Renderer> {
    SmoothScroll {
        content: content.into(),
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for SmoothScroll<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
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

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();

        match event {
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x, y },
            }) if cursor.is_over(layout.bounds()) => {
                // Accumulate ~38 logical px per line (114 px per 3-line Windows notch)
                // and animate smoothly across frames at native display refresh rate.
                const PX_PER_LINE: f32 = 38.0;
                // Reverse direction resets opposing momentum immediately for snappy feel.
                if state.pending_y.signum() != y.signum() && *y != 0.0 {
                    state.pending_y = 0.0;
                }
                if state.pending_x.signum() != x.signum() && *x != 0.0 {
                    state.pending_x = 0.0;
                }
                state.pending_x = (state.pending_x + *x * PX_PER_LINE).clamp(-900.0, 900.0);
                state.pending_y = (state.pending_y + *y * PX_PER_LINE).clamp(-900.0, 900.0);
                state.last_frame = Some(Instant::now());
                shell.capture_event();
                shell.request_redraw();
                return;
            }
            Event::Window(window::Event::RedrawRequested(now))
                if state.pending_x.abs() > 0.25 || state.pending_y.abs() > 0.25 =>
            {
                let dt = state
                    .last_frame
                    .map(|prev| now.saturating_duration_since(prev).as_secs_f32())
                    .unwrap_or(1.0 / 120.0)
                    .clamp(0.001, 0.05);
                state.last_frame = Some(*now);

                // Critically smooth ~45ms exponential glide (6-12 frames at 160 Hz).
                let factor = 1.0 - (-22.0 * dt).exp();
                let step_x = if state.pending_x.abs() <= 0.6 {
                    let v = state.pending_x;
                    state.pending_x = 0.0;
                    v
                } else {
                    let v = state.pending_x * factor;
                    state.pending_x -= v;
                    v
                };
                let step_y = if state.pending_y.abs() <= 0.6 {
                    let v = state.pending_y;
                    state.pending_y = 0.0;
                    v
                } else {
                    let v = state.pending_y * factor;
                    state.pending_y -= v;
                    v
                };

                // Use cursor inside bounds so the inner Scrollable accepts the pixel scroll
                // even if the cursor briefly drifted out while momentum finishes.
                let synth_cursor = if cursor.is_over(layout.bounds()) {
                    cursor
                } else {
                    mouse::Cursor::Available(layout.bounds().center())
                };
                let synth_event = Event::Mouse(mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Pixels {
                        x: step_x,
                        y: step_y,
                    },
                });
                self.content.as_widget_mut().update(
                    &mut tree.children[0],
                    &synth_event,
                    layout,
                    synth_cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );

                if state.pending_x.abs() > 0.25 || state.pending_y.abs() > 0.25 {
                    shell.request_redraw();
                } else {
                    state.pending_x = 0.0;
                    state.pending_y = 0.0;
                    state.last_frame = None;
                }
            }
            _ => {}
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

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<SmoothScroll<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(widget: SmoothScroll<'a, Message, Theme, Renderer>) -> Self {
        Self::new(widget)
    }
}
