use crate::{
    egui_winit_wgpu_context::EguiWinitWgpuContext, fonts::load_system_font, preferences::Theme,
    window::WindowExt, window_icon::window_icon,
};
use anyhow::Result;
use egui::{pos2, vec2, CentralPanel, Context, FontDefinitions, Rect, UiBuilder, Visuals};
use raw_window_handle::RawWindowHandle;
use std::{env, sync::Arc};
use winit::{
    event_loop::ActiveEventLoop,
    window::{Window, WindowAttributes, WindowId},
};

const RECOMMAND_HEIGHT: f64 = 200.0;
const RECOMMAND_WIDTH: f64 = 360.0;

pub struct AboutWindow {
    context: EguiWinitWgpuContext,
    window: Arc<Window>,
}

impl WindowExt for AboutWindow {
    fn new(
        event_loop: &ActiveEventLoop,
        parent: Option<RawWindowHandle>,
        theme: Theme,
    ) -> Result<Self> {
        let mut attrs = WindowAttributes::default()
            .with_title("About")
            .with_inner_size(winit::dpi::LogicalSize::new(
                RECOMMAND_WIDTH,
                RECOMMAND_HEIGHT,
            ))
            .with_resizable(false)
            .with_window_icon(window_icon());

        attrs = unsafe { attrs.with_parent_window(parent) };

        let window = event_loop.create_window(attrs)?;
        let window = Arc::new(window);

        let mut context = EguiWinitWgpuContext::new(window.clone())?;

        let mut egui_ctx = context.context_mut();

        let is_dark = theme == Theme::Dark;
        if (egui_ctx.theme() == egui::Theme::Dark) != is_dark {
            egui_ctx.set_visuals(if is_dark {
                Visuals::dark()
            } else {
                Visuals::light()
            });
        }

        setup_fonts(&mut egui_ctx);

        Ok(Self { context, window })
    }

    fn handle_window_event(&mut self, event: &winit::event::WindowEvent) -> bool {
        self.context.handle_window_event(&self.window, event)
    }

    fn on_resized(&mut self, width: u32, height: u32) {
        self.context.on_resized(width, height);
    }

    fn on_scaled(&mut self, scale_factor: f32) {
        self.context.on_scaled(scale_factor);
    }

    fn render(&mut self) {
        self.context.render(&self.window, |ui| {
            CentralPanel::default().show(ui, |ui| {
                let widget_size = ui.available_size();
                let content_size =
                    widget_size.min(vec2(RECOMMAND_WIDTH as f32, RECOMMAND_HEIGHT as f32));

                let padding = 20.0;

                let rect = Rect::from_center_size(
                    pos2(widget_size.x / 2.0, widget_size.y / 2.0),
                    vec2(
                        content_size.x - padding * 2.0,
                        content_size.y - padding * 2.0,
                    ),
                );
                let builder = UiBuilder::new().max_rect(rect);

                ui.scope_builder(builder, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading("WgShadertoy");
                        ui.strong(env!("CARGO_PKG_VERSION"));
                        if let Some(hash) = option_env!("GIT_COMMIT_HASH") {
                            ui.strong(hash);
                        }
                    });

                    ui.centered_and_justified(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(format!("{}: ", fl!("about_homepage")));
                            ui.hyperlink(env!("CARGO_PKG_HOMEPAGE"));
                        })
                    });
                });
            });
        });
    }

    fn request_redraw(&self) {
        self.window.request_redraw();
    }

    fn window_id(&self) -> WindowId {
        self.window.id()
    }
}

fn setup_fonts(ctx: &mut Context) {
    let mut fonts = FontDefinitions::default();

    load_system_font(&mut fonts);

    ctx.set_fonts(fonts);
}
