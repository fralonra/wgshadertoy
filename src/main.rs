#![windows_subsystem = "windows"]

#[macro_use]
mod macros;

mod app;
mod egui_winit_wgpu_context;
mod event;
mod example;
mod fonts;
mod fps_counter;
mod fs;
mod i18n;
mod preferences;
mod shortcut;
mod ui;
mod window;
mod window_icon;
mod windows;

fn main() {
    env_logger::init();

    if let Err(err) = app::run_app() {
        log::error!("Failed to initialize WgShadertoy: {}", err);
    }
}
