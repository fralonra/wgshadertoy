use anyhow::Result;
use egui::{ClippedPrimitive, Context, Ui};
use egui_wgpu::{winit::Painter, RendererOptions, WgpuConfiguration};
use egui_winit::State;
use std::{num::NonZeroU32, sync::Arc};
use winit::{event::WindowEvent, window::Window};

pub struct EguiWinitWgpuContext {
    context: Context,
    painter: Painter,
    state: State,
}

impl EguiWinitWgpuContext {
    pub fn new(window: Arc<Window>) -> Result<Self> {
        let context = Context::default();

        let mut painter = futures::executor::block_on(Painter::new(
            context.clone(),
            WgpuConfiguration::default(),
            true,
            RendererOptions::PREDICTABLE,
        ));

        let viewport_id = context.viewport_id();

        futures::executor::block_on(painter.set_window(viewport_id, Some(window.clone())))?;

        let state = State::new(
            context.clone(),
            viewport_id,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            None,
            painter.max_texture_side(),
        );

        Ok(Self {
            context,
            painter,
            state,
        })
    }

    pub fn context_mut(&mut self) -> &mut Context {
        &mut self.context
    }

    pub fn handle_window_event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        self.state.on_window_event(window, event).repaint
    }

    pub fn on_resized(&mut self, width: u32, height: u32) {
        self.painter.on_window_resized(
            self.context.viewport_id(),
            NonZeroU32::new(width).unwrap(),
            NonZeroU32::new(height).unwrap(),
        );
    }

    pub fn on_scaled(&mut self, scale_factor: f32) {
        self.context.set_zoom_factor(scale_factor);
    }

    pub fn render(&mut self, window: &Arc<Window>, mut run_ui: impl FnMut(&mut Ui)) {
        let raw_input = self.state.take_egui_input(window);

        let mut full_output = self.context.run_ui(raw_input, |ui| {
            run_ui(ui);
        });

        self.state
            .handle_platform_output(window, full_output.platform_output);

        let clipped_primitives: &[ClippedPrimitive] = &self
            .context
            .tessellate(full_output.shapes, full_output.pixels_per_point);

        self.painter.paint_and_update_textures(
            self.context.viewport_id(),
            window.scale_factor() as f32,
            egui::Color32::BLACK.to_normalized_gamma_f32(),
            clipped_primitives,
            &mut full_output.textures_delta,
            vec![],
            window,
        );
    }
}
