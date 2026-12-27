use std::sync::Arc;

use anyhow::Result;
use egui::{FontData, Theme, Visuals};
use raw_window_handle::RawWindowHandle;
use wgs_runtime_wgpu::Runtime;
use winit::{
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoopProxy},
    window::{Window, WindowAttributes},
};

use crate::{egui_winit_wgpu_context::EguiWinitWgpuContext, event::UserEvent, fonts::setup_fonts};

pub trait WindowExt {
    fn new(
        parent: Option<RawWindowHandle>,
        event_loop: &ActiveEventLoop,
        theme: Theme,
    ) -> Result<Self>
    where
        Self: Sized;

    fn handle_user_event(
        &mut self,
        _event: &UserEvent,
        _proxy: &EventLoopProxy<UserEvent>,
    ) -> bool {
        false
    }

    fn handle_window_event(&mut self, _event: &WindowEvent) -> bool {
        false
    }

    fn render(&mut self, proxy: &EventLoopProxy<UserEvent>);

    fn window(&self) -> &Window;
}

pub fn create_context(
    window: Arc<Window>,
    theme: Theme,
    extra_fonts: Vec<(&str, FontData)>,
) -> Result<EguiWinitWgpuContext> {
    let context = EguiWinitWgpuContext::new(window)?;
    init_context(&context, theme, extra_fonts);
    Ok(context)
}

pub fn create_context_with_runtime(
    window: Arc<Window>,
    runtime: &Runtime,
    theme: Theme,
    extra_fonts: Vec<(&str, FontData)>,
) -> Result<EguiWinitWgpuContext> {
    let context = EguiWinitWgpuContext::new_with_runtime(window, runtime)?;
    init_context(&context, theme, extra_fonts);
    Ok(context)
}

pub fn create_window(
    parent: Option<RawWindowHandle>,
    event_loop: &ActiveEventLoop,
    mut window_attributes: WindowAttributes,
) -> Result<Window> {
    if parent.is_some() {
        window_attributes = unsafe { window_attributes.with_parent_window(parent) };
    }

    Ok(event_loop.create_window(window_attributes)?)
}

fn init_context(context: &EguiWinitWgpuContext, theme: Theme, extra_fonts: Vec<(&str, FontData)>) {
    let egui_ctx = context.context();
    egui_ctx.set_visuals(if theme == Theme::Dark {
        Visuals::dark()
    } else {
        Visuals::light()
    });

    setup_fonts(egui_ctx, extra_fonts);
}
