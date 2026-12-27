use anyhow::Result;
use egui::{
    epaint::ClippedShape, ClippedPrimitive, ColorImage, Context, FullOutput, PlatformOutput,
    TextureHandle, TextureOptions, Ui,
};
use egui_wgpu::{winit::Painter, RendererOptions, WgpuConfiguration};
use egui_winit::{pixels_per_point, EventResponse, State};
use std::sync::Arc;
use wgs_runtime_wgpu::Runtime;
use winit::{event::WindowEvent, window::Window};

pub struct EguiWinitWgpuContext {
    painter: Option<Painter>,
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
            context,
            viewport_id,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            None,
            painter.max_texture_side(),
        );

        let painter = Some(painter);
        Ok(Self { painter, state })
    }

    pub fn new_with_runtime(window: Arc<Window>, runtime: &Runtime) -> Result<Self> {
        let context = Context::default();
        let viewport_id = context.viewport_id();

        let state = State::new(
            context,
            viewport_id,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            None,
            Some(runtime.device_ref().limits().max_texture_dimension_2d as usize),
        );

        Ok(Self {
            painter: None,
            state,
        })
    }

    pub fn context(&self) -> &Context {
        self.state.egui_ctx()
    }

    pub fn handle_platform_output(&mut self, window: &Window, platform_output: PlatformOutput) {
        self.state.handle_platform_output(window, platform_output);
    }

    pub fn handle_window_event(&mut self, window: &Window, event: &WindowEvent) -> EventResponse {
        if let WindowEvent::Resized(physical_size) = event {
            if let Some(painter) = &mut self.painter {
                painter.on_window_resized(
                    self.state.egui_ctx().viewport_id(),
                    physical_size.width.try_into().unwrap(),
                    physical_size.height.try_into().unwrap(),
                )
            }
        }
        self.state.on_window_event(window, event)
    }

    pub fn load_texture(&self, width: u32, height: u32, data: &[u8]) -> TextureHandle {
        self.state.egui_ctx().load_texture(
            "debug",
            Arc::new(ColorImage::from_rgba_unmultiplied(
                [width as usize, height as usize],
                data,
            )),
            TextureOptions::LINEAR,
        )
    }

    pub fn prepare_full_output(
        &mut self,
        window: &Window,
        run_ui: impl FnMut(&mut Ui),
    ) -> FullOutput {
        let raw_input = self.state.take_egui_input(window);

        self.state.egui_ctx().run_ui(raw_input, run_ui)
    }

    pub fn prepare_render_stuff(
        &mut self,
        window: &Window,
        shapes: Vec<ClippedShape>,
    ) -> (f32, Vec<ClippedPrimitive>) {
        let context = self.state.egui_ctx();
        let pixels_per_point = pixels_per_point(context, window);
        let clipped_primitives = context.tessellate(shapes, pixels_per_point);

        (pixels_per_point, clipped_primitives)
    }

    pub fn render_to_window(&mut self, window: &Arc<Window>, run_ui: impl FnMut(&mut Ui)) {
        let mut full_output = self.prepare_full_output(window, run_ui);
        let (pixels_per_point, clipped_primitives) =
            self.prepare_render_stuff(window, full_output.shapes);

        self.handle_platform_output(window, full_output.platform_output);

        let context = self.state.egui_ctx();
        if let Some(painter) = &mut self.painter {
            painter.paint_and_update_textures(
                context.viewport_id(),
                pixels_per_point,
                egui::Color32::BLACK.to_normalized_gamma_f32(),
                &clipped_primitives,
                &mut full_output.textures_delta,
                vec![],
                window,
            );
        }
    }
}
