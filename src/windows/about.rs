use crate::{
    egui_winit_wgpu_context::EguiWinitWgpuContext,
    event::UserEvent,
    window::{create_context, WindowExt},
    window_icon::window_icon,
};
use anyhow::Result;
use egui::{pos2, vec2, CentralPanel, Rect, Theme, UiBuilder};
use raw_window_handle::RawWindowHandle;
use std::{env, sync::Arc};
use winit::{
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoopProxy},
    window::{Window, WindowAttributes},
};

const RECOMMEND_HEIGHT: f64 = 200.0;
const RECOMMEND_WIDTH: f64 = 360.0;

pub struct AboutWindow {
    context: EguiWinitWgpuContext,
    window: Arc<Window>,
}

impl WindowExt for AboutWindow {
    fn new(
        parent: Option<RawWindowHandle>,
        event_loop: &ActiveEventLoop,
        theme: Theme,
    ) -> Result<Self> {
        let mut attrs = WindowAttributes::default()
            .with_title("About")
            .with_inner_size(LogicalSize::new(RECOMMEND_WIDTH, RECOMMEND_HEIGHT))
            .with_resizable(false)
            .with_window_icon(window_icon());

        attrs = unsafe { attrs.with_parent_window(parent) };

        let window = event_loop.create_window(attrs)?;
        let window = Arc::new(window);

        let context = create_context(window.clone(), theme, vec![])?;

        Ok(Self { context, window })
    }

    fn handle_window_event(&mut self, event: &WindowEvent) -> bool {
        let resp = self.context.handle_window_event(&self.window, event);

        if resp.repaint {
            self.window.request_redraw();
        }

        resp.consumed
    }

    fn render(&mut self, _proxy: &EventLoopProxy<UserEvent>) {
        self.context.render_to_window(&self.window, |ui| {
            CentralPanel::default().show(ui, |ui| {
                let widget_size = ui.available_size();
                let content_size =
                    widget_size.min(vec2(RECOMMEND_WIDTH as f32, RECOMMEND_HEIGHT as f32));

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

    fn window(&self) -> &Window {
        &self.window
    }
}
