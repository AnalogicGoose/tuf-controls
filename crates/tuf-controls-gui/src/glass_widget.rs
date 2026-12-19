use std::sync::Arc;

use iced::advanced::image::{self, Image};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell, overlay};
use iced::{
    Background, Border, Color, Element, Event, Length, Padding, Rectangle, Shadow, Size, Vector,
    mouse,
};
use spark_glass::{GlassInteraction, GlassPreset};

use crate::glass_engine::{GlassEngine, GlassRenderParams};
use crate::settings::GlassBackdropStyle;

pub struct GlassBackdrop {
    engine: Arc<GlassEngine>,
    style: GlassBackdropStyle,
    dark_mode: bool,
    rgb_accent: [u8; 3],
    width: Length,
    height: Length,
}

impl GlassBackdrop {
    pub fn new(
        engine: Arc<GlassEngine>,
        style: GlassBackdropStyle,
        dark_mode: bool,
        rgb_accent: [u8; 3],
    ) -> Self {
        Self {
            engine,
            style,
            dark_mode,
            rgb_accent,
            width: Length::Fill,
            height: Length::Fill,
        }
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for GlassBackdrop
where
    Renderer: renderer::Renderer + image::Renderer<Handle = iced::widget::image::Handle>,
{
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = limits.resolve(self.width, self.height, Size::ZERO);
        layout::Node::new(size)
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let w = bounds.width.round().max(1.0) as u32;
        let h = bounds.height.round().max(1.0) as u32;

        let handle =
            self.engine
                .get_or_render_backdrop(self.style, self.dark_mode, self.rgb_accent, w, h);

        renderer.draw_image(
            Image::new(handle)
                .filter_method(image::FilterMethod::Nearest)
                .snap(true),
            bounds,
            *viewport,
        );
    }
}

impl<'a, Message, Theme, Renderer> From<GlassBackdrop> for Element<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer + image::Renderer<Handle = iced::widget::image::Handle> + 'a,
{
    fn from(backdrop: GlassBackdrop) -> Self {
        Element::new(backdrop)
    }
}

pub struct GlassFrame<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    child: Element<'a, Message, Theme, Renderer>,
    engine: Arc<GlassEngine>,
    params: GlassRenderParams,
    preset: GlassPreset,
    selected: bool,
    accent_color: Color,
    padding: Padding,
    width: Length,
    height: Length,
    max_radius: Option<f32>,
    sample_bounds: Option<Rectangle>,
}

impl<'a, Message, Theme, Renderer> GlassFrame<'a, Message, Theme, Renderer> {
    pub fn new(
        child: impl Into<Element<'a, Message, Theme, Renderer>>,
        engine: Arc<GlassEngine>,
        params: GlassRenderParams,
        preset: GlassPreset,
    ) -> Self {
        Self {
            child: child.into(),
            engine,
            params,
            preset,
            selected: false,
            accent_color: Color::from_rgb8(90, 200, 250),
            padding: Padding::from(0),
            width: Length::Shrink,
            height: Length::Shrink,
            max_radius: None,
            sample_bounds: None,
        }
    }

    pub fn max_radius(mut self, radius: f32) -> Self {
        self.max_radius = Some(radius);
        self
    }

    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn accent(mut self, color: Color) -> Self {
        self.accent_color = color;
        self
    }

    /// Optional explicit backdrop sample size (used inside small live previews).
    pub fn sample_size(mut self, width: f32, height: f32) -> Self {
        self.sample_bounds = Some(Rectangle::new(
            iced::Point::ORIGIN,
            Size::new(width, height),
        ));
        self
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for GlassFrame<'_, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer + image::Renderer<Handle = iced::widget::image::Handle>,
{
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn size_hint(&self) -> Size<Length> {
        self.size()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.child));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let content_limits = limits.width(self.width).height(self.height);
        let child_limits = content_limits.shrink(self.padding);
        let child_node =
            self.child
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &child_limits);
        let size = content_limits.resolve(
            self.width,
            self.height,
            child_node.size().expand(self.padding),
        );
        layout::Node::with_children(
            size,
            vec![child_node.move_to(iced::Point::new(self.padding.left, self.padding.top))],
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        if let Some(child_layout) = layout.children().next() {
            self.child.as_widget_mut().operate(
                &mut tree.children[0],
                child_layout,
                renderer,
                operation,
            );
        }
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
        if let Some(child_layout) = layout.children().next() {
            self.child.as_widget_mut().update(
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

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if let Some(child_layout) = layout.children().next() {
            self.child.as_widget().mouse_interaction(
                &tree.children[0],
                child_layout,
                cursor,
                viewport,
                renderer,
            )
        } else {
            mouse::Interaction::None
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let child_layout = layout.children().next()?;
        self.child.as_widget_mut().overlay(
            &mut tree.children[0],
            child_layout,
            renderer,
            viewport,
            translation,
        )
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
        let bounds = layout.bounds();
        let Some(child_clip) = bounds.intersection(viewport) else {
            return;
        };

        // Do not vary GlassInteraction on hover for container frames to prevent full-card
        // re-renders on mouse move; buttons inside handle hover feedback instantaneously.
        let interaction = if self.selected {
            GlassInteraction::Selected
        } else {
            GlassInteraction::Idle
        };

        let radius = crate::glass_engine::effective_corner_radius(
            self.preset,
            bounds.height,
            self.max_radius,
        );
        let sample_vp = self.sample_bounds.unwrap_or(*viewport);
        let win_w = sample_vp.width.round().max(1.0) as u32;
        let win_h = sample_vp.height.round().max(1.0) as u32;
        let rel_x = if self.sample_bounds.is_some() {
            (bounds.x - viewport.x).round() as i32
        } else {
            (bounds.x - sample_vp.x).round() as i32
        };
        let rel_y = if self.sample_bounds.is_some() {
            (bounds.y - viewport.y).round() as i32
        } else {
            (bounds.y - sample_vp.y).round() as i32
        };
        let rect_w = bounds.width.round().max(2.0) as u32;
        let rect_h = bounds.height.round().max(2.0) as u32;

        // Cached glass image includes the pre-baked soft drop shadow (avoids iced_tiny_skia's
        // unclipped, slow per-frame CPU Quad::shadow path).
        let (handle, pad_px) = self.engine.get_or_render_surface(
            self.params,
            self.preset,
            self.max_radius,
            interaction,
            win_w,
            win_h,
            rel_x,
            rel_y,
            rect_w,
            rect_h,
        );

        let pad = pad_px as f32;
        let img_bounds = Rectangle {
            x: bounds.x - pad,
            y: bounds.y - pad,
            width: bounds.width + pad * 2.0,
            height: bounds.height + pad * 2.0,
        };
        renderer.draw_image(
            Image::new(handle)
                .filter_method(image::FilterMethod::Nearest)
                .snap(true),
            img_bounds,
            *viewport,
        );

        // Put child quads (buttons, borders, sliders, checkboxes) in a higher layer so
        // iced_tiny_skia draws them ON TOP of the glass image instead of underneath it.
        renderer.with_layer(child_clip, |renderer| {
            if self.selected {
                renderer.fill_quad(
                    Quad {
                        bounds,
                        border: Border {
                            color: self.accent_color,
                            width: 1.5,
                            radius: radius.into(),
                        },
                        shadow: Shadow::default(),
                        snap: false,
                    },
                    Background::Color(Color::TRANSPARENT),
                );
            }

            if let Some(child_layout) = layout.children().next() {
                self.child.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    child_layout,
                    cursor,
                    viewport,
                );
            }
        });
    }
}

impl<'a, Message, Theme, Renderer> From<GlassFrame<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: renderer::Renderer + image::Renderer<Handle = iced::widget::image::Handle> + 'a,
{
    fn from(frame: GlassFrame<'a, Message, Theme, Renderer>) -> Self {
        Element::new(frame)
    }
}
