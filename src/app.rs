use crate::{
    event::UserEvent,
    i18n::select_system_locales,
    window::WindowExt,
    windows::{AboutWindow, MainWindow},
};
use anyhow::Result;
use egui::Theme;
use raw_window_handle::RawWindowHandle;
use std::collections::HashMap;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::WindowId,
};

pub struct App {
    event_proxy: EventLoopProxy<UserEvent>,
    main_window_id: Option<WindowId>,
    windows: HashMap<WindowId, Box<dyn WindowExt>>,
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(window) = self.create_window::<MainWindow>(None, event_loop) else {
            panic!("Failed to create main window. Existing.");
        };

        self.main_window_id = Some(window.window().id());
        self.windows.insert(window.window().id(), window);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        let Some(main_window) = self
            .main_window_id
            .map(|id| self.windows.get_mut(&id))
            .flatten()
        else {
            panic!("Failed to find main window. Existing.");
        };

        if main_window.handle_user_event(&event, &self.event_proxy) {
            return;
        }

        match event {
            UserEvent::OpenAbout => {
                if let Some(window) = self.create_window::<AboutWindow>(None, event_loop) {
                    self.windows.insert(window.window().id(), window);
                }
            }
            UserEvent::Quit => {
                self.windows.clear();

                event_loop.exit();

                return;
            }
            _ => {}
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let consumed = self
            .windows
            .get_mut(&window_id)
            .map(|window| window.handle_window_event(&event))
            .unwrap_or_default();
        if consumed {
            return;
        }

        match event {
            WindowEvent::CloseRequested => {
                if self.is_main_window(&window_id) {
                    self.windows.clear();

                    event_loop.exit();
                } else {
                    self.windows.remove(&window_id);
                }
            }
            WindowEvent::RedrawRequested => {
                if let Some(window) = self.windows.get_mut(&window_id) {
                    window.render(&self.event_proxy);
                }
            }
            _ => {}
        }
    }
}

impl App {
    pub fn new(event_loop: &EventLoop<UserEvent>) -> Self {
        Self {
            event_proxy: event_loop.create_proxy(),
            main_window_id: None,
            windows: HashMap::default(),
        }
    }

    fn create_window<W: WindowExt + 'static>(
        &self,
        parent: Option<RawWindowHandle>,
        event_loop: &ActiveEventLoop,
    ) -> Option<Box<W>> {
        match W::new(parent, event_loop, Theme::Dark) {
            Ok(window) => Some(Box::new(window)),
            Err(err) => {
                log::error!("Failed to create window: {}", err);
                None
            }
        }
    }

    fn is_main_window(&self, window_id: &WindowId) -> bool {
        self.main_window_id
            .map(|id| id == *window_id)
            .unwrap_or_default()
    }
}

pub fn run_app() -> Result<()> {
    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Poll);

    select_system_locales()?;

    let mut app = App::new(&event_loop);

    Ok(event_loop.run_app(&mut app)?)
}
