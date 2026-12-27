use crate::{
    egui_winit_wgpu_context::EguiWinitWgpuContext,
    event::{AppStatus, UserEvent},
    example::Example,
    fps_counter::FpsCounter,
    fs::{create_file, select_file, select_texture, write_file},
    i18n::{select_locales, select_system_locales, LANGUAGES},
    preferences::Preferences,
    shortcut::Shortcut,
    ui::{code_font, CodeTheme, Highlighter, ImageUpload},
    window::{create_context_with_runtime, create_window, WindowExt},
    window_icon::window_icon,
};
use anyhow::{bail, Result};
use egui::{
    vec2, Align, Button, CentralPanel, Color32, FontData, Layout, MenuBar, Panel, ScrollArea,
    TextBuffer, TextEdit, TextureHandle, Theme, Vec2, Visuals,
};
use egui_wgpu::{
    wgpu::{self, rwh::RawWindowHandle},
    Renderer, RendererOptions, ScreenDescriptor,
};
use egui_winit::winit::{
    dpi::{LogicalSize, Size},
    event::{MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoopProxy},
    window::{Window, WindowAttributes},
};
use image::ColorType;
use material_icons::{icon_to_char, Icon};
use std::{
    fs::read,
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};
use wgs_core::WgsData;
use wgs_runtime_wgpu::{Runtime, RuntimeExt, Viewport};

const RECOMMEND_HEIGHT: f64 = 720.0;
const RECOMMEND_WIDTH: f64 = 1280.0;

struct EditContext {
    frag: String,
    name: String,
}

pub struct MainWindow<'a> {
    context: EguiWinitWgpuContext,
    cursor: Vec2,
    edit_context: EditContext,
    fps: Option<usize>,
    fps_counter: FpsCounter,
    has_validation_error: bool,
    highlighter: Highlighter,
    is_runtime_pressed: bool,
    preferences: Preferences,
    runtime: Runtime<'a>,
    shortcut: Shortcut,
    status: AppStatus,
    status_clock: Instant,
    textures: Vec<TextureHandle>,
    ui_renderer: Renderer,
    window: Arc<Window>,
    wgs_path: Option<PathBuf>,
}

impl WindowExt for MainWindow<'_> {
    fn new(
        parent: Option<RawWindowHandle>,
        event_loop: &ActiveEventLoop,
        theme: Theme,
    ) -> Result<Self> {
        let window = create_window(
            parent,
            event_loop,
            WindowAttributes::default()
                .with_title("WgShadertoy")
                .with_min_inner_size(Size::Logical(LogicalSize::new(720.0, 360.0)))
                .with_inner_size(Size::Logical(LogicalSize::new(
                    RECOMMEND_WIDTH,
                    RECOMMEND_HEIGHT,
                )))
                .with_window_icon(window_icon()),
        )?;
        try_resize_window(&window);

        let window = Arc::new(window);
        let inner_size = window.inner_size();
        let width = inner_size.width as f32;
        let height = inner_size.height as f32;

        let wgs = WgsData::default();
        let edit_context = EditContext {
            frag: wgs.frag(),
            name: wgs.name(),
        };

        let mut runtime = futures::executor::block_on(Runtime::new(
            window.clone(),
            wgs,
            Some(Viewport {
                x: width,
                width: width / 2.0,
                height,
                ..Default::default()
            }),
        ))?;
        runtime.resize(width, height);

        let context = create_context_with_runtime(
            window.clone(),
            &runtime,
            theme,
            vec![(
                "MaterialIcons-Regular",
                FontData::from_static(material_icons::FONT),
            )],
        )?;

        let ui_renderer = Renderer::new(
            runtime.device_ref(),
            runtime.format(),
            RendererOptions::PREDICTABLE,
        );

        Ok(Self {
            context,
            cursor: Vec2::ZERO,
            edit_context,
            fps: None,
            fps_counter: FpsCounter::new(),
            has_validation_error: false,
            highlighter: Highlighter::default(),
            is_runtime_pressed: false,
            preferences: Preferences::default(),
            runtime,
            shortcut: Shortcut::new(),
            status: AppStatus::Info("Shader compiled successfully!".to_owned()),
            status_clock: Instant::now(),
            textures: vec![],
            ui_renderer,
            window,
            wgs_path: None,
        })
    }

    fn handle_user_event(&mut self, event: &UserEvent, _proxy: &EventLoopProxy<UserEvent>) -> bool {
        let mut update_result = None;
        let mut consume = true;

        match event {
            UserEvent::CaptureImage => {
                let filename = format!(
                    "Capture_{}.{}",
                    self.runtime
                        .wgs()
                        .name()
                        .to_ascii_lowercase()
                        .replace(" ", "_"),
                    "png"
                );
                self.runtime.request_capture_image(
                    &self.graphic_viewport(),
                    move |runtime, width, height, buffer| {
                        runtime.pause();

                        on_image_captured(width, height, buffer, &filename);

                        runtime.resume();
                    },
                );
            }
            UserEvent::ChangeTexture(index) => {
                if let Some(path) = select_texture() {
                    match open_image(path) {
                        Ok((width, height, data)) => {
                            self.change_texture(*index, width, height, &data);
                            self.runtime.change_texture(*index, width, height, data);
                        }
                        Err(err) => {
                            log::error!("Failed to open texture: {}", err);

                            self.change_status(AppStatus::Error(format!(
                                "{}: {}",
                                fl!("status_err_open_texture"),
                                err
                            )));
                        }
                    }
                }
            }
            UserEvent::NewFile => {
                let wgs = WgsData::default();
                self.wgs_path = None;

                self.reset_textures();
                self.edit_context.frag = wgs.frag();
                self.edit_context.name = wgs.name();

                update_result = Some(self.runtime.load(wgs));

                self.window.set_title(&self.format_title());
            }
            UserEvent::OpenExample(example) => match load_wgs_from_buffer(example.data()) {
                Ok(wgs) => {
                    self.wgs_path = None;

                    self.load_wgs(&wgs);

                    update_result = Some(self.runtime.load(wgs));

                    self.window.set_title(&self.format_title());
                }
                Err(err) => {
                    log::error!("Failed to open example: {}", err);

                    self.change_status(AppStatus::Error(format!(
                        "{}: {}",
                        fl!("status_err_open_example"),
                        err
                    )));
                }
            },
            UserEvent::OpenFile => {
                if let Some(path) = select_file() {
                    match load_wgs_from_file(&path) {
                        Ok(wgs) => {
                            self.wgs_path = Some(path);

                            self.load_wgs(&wgs);

                            update_result = Some(self.runtime.load(wgs));

                            self.window.set_title(&self.format_title());
                        }
                        Err(err) => {
                            log::error!("Failed to open file: {}", err);

                            self.change_status(AppStatus::Error(format!(
                                "{}: {}",
                                fl!("status_err_open_file"),
                                err
                            )));
                        }
                    }
                }
            }
            UserEvent::OpenTexture => {
                if let Some(path) = select_texture() {
                    match open_image(path) {
                        Ok((width, height, data)) => {
                            self.add_texture(width, height, &data);
                            self.runtime.add_texture(width, height, data);
                        }
                        Err(err) => {
                            log::error!("Failed to open texture: {}", err);

                            self.change_status(AppStatus::Error(format!(
                                "{}: {}",
                                fl!("status_err_open_texture"),
                                err
                            )));
                        }
                    }
                }
            }
            UserEvent::Pause => {
                self.runtime.pause();
            }
            UserEvent::RemoveTexture(index) => {
                self.runtime.remove_texture(*index);
                self.remove_texture(*index);
            }
            UserEvent::RequestRedraw => {
                self.runtime.set_wgs_frag(&self.edit_context.frag);

                update_result = Some(self.runtime.compile());
            }
            UserEvent::Restart => {
                self.runtime.restart();
            }
            UserEvent::Resume => {
                self.runtime.resume();
            }
            UserEvent::SaveFile => {
                if let Some(title) = self.save_file() {
                    self.window.set_title(&title);
                }
            }
            UserEvent::SaveFileAs => {
                if let Some(title) = self.save_file_as() {
                    self.window.set_title(&title);
                }
            }
            _ => {
                consume = false;
            }
        }

        if let Some(result) = update_result {
            self.has_validation_error = false;

            match result {
                Ok(()) => {
                    self.change_status(AppStatus::Info(fl!("status_compile_ok")));

                    self.window.request_redraw();
                }
                Err(err) => {
                    self.change_status(AppStatus::Error(err.to_string()));
                }
            }
        }

        consume
    }

    fn handle_window_event(&mut self, event: &WindowEvent) -> bool {
        let mut consumed_by_runtime = false;
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = vec2(position.x as f32, position.y as f32);

                if self
                    .graphic_viewport()
                    .contains(self.cursor.x, self.cursor.y)
                {
                    self.runtime.update_cursor([
                        self.cursor.x - self.window.inner_size().width as f32 / 2.0,
                        self.cursor.y,
                    ]);

                    consumed_by_runtime = true;
                }
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => {
                if self
                    .graphic_viewport()
                    .contains(self.cursor.x, self.cursor.y)
                {
                    if state.is_pressed() {
                        self.is_runtime_pressed = true;
                        self.runtime.update_mouse_press();
                    } else {
                        self.is_runtime_pressed = false;
                        self.runtime.update_mouse_release();
                    }

                    consumed_by_runtime = true;
                } else if !state.is_pressed() && self.is_runtime_pressed {
                    self.is_runtime_pressed = false;
                    self.runtime.update_mouse_release();
                }
            }
            WindowEvent::Resized(physical_size) => {
                self.runtime
                    .resize(physical_size.width as f32, physical_size.height as f32);
            }
            _ => {}
        }

        if consumed_by_runtime {
            return true;
        }

        let resp = self.context.handle_window_event(&self.window, event);
        if resp.repaint {
            self.window.request_redraw();
        }

        resp.consumed
    }

    fn render(&mut self, proxy: &EventLoopProxy<UserEvent>) {
        if self.status_clock.elapsed().as_secs() > 5 {
            self.status = AppStatus::Idle;
        }

        if let Some(error_scope) = self.runtime.pop_error_scope() {
            self.has_validation_error = true;

            if let wgpu::Error::Validation { description, .. } = error_scope {
                log::error!("Validation error: {:?}", description);
            }

            self.change_status(AppStatus::Error(fl!("status_err_valid")));
        }

        if let Err(error) = self.render_impl(proxy) {
            log::warn!("Failed to render: {}", error);
        }

        if self.preferences.record_fps {
            let fps = self.fps_counter.tick();

            log::info!("FPS: {}", fps);

            self.fps = Some(fps);
        } else if self.fps.is_some() {
            self.fps = None;
        }
    }

    fn window(&self) -> &Window {
        &self.window
    }
}

impl MainWindow<'_> {
    fn add_texture(&mut self, width: u32, height: u32, data: &[u8]) {
        self.textures
            .push(self.context.load_texture(width, height, data));
    }

    fn change_status(&mut self, status: AppStatus) {
        self.status = status;

        self.status_clock = Instant::now();
    }

    fn change_texture(&mut self, index: usize, width: u32, height: u32, data: &[u8]) {
        self.textures[index] = self.context.load_texture(width, height, data);
    }

    fn format_title(&self) -> String {
        format!("[{}] - WgShadertoy", self.runtime.wgs().name())
    }

    fn graphic_viewport(&self) -> Viewport {
        let size = self.window.inner_size();
        let half_width = size.width as f32 / 2.0;
        Viewport {
            x: half_width,
            y: 0.0,
            width: half_width,
            height: size.height as f32,
            ..Default::default()
        }
    }

    fn load_wgs(&mut self, wgs: &WgsData) {
        self.reset_textures();

        for texture in wgs.textures_ref() {
            self.add_texture(texture.width, texture.height, &texture.data);
        }

        self.edit_context.frag = wgs.frag();
        self.edit_context.name = wgs.name();
    }

    fn remove_texture(&mut self, index: usize) {
        let _ = self.textures.remove(index);
    }

    fn render_impl(&mut self, proxy: &EventLoopProxy<UserEvent>) -> Result<()> {
        self.runtime.frame_start()?;

        let viewport = self.graphic_viewport();

        if !self.has_validation_error {
            self.runtime.set_viewport(Some(viewport.clone()));

            self.runtime.render()?;
        }

        let can_capture = self.runtime.is_capture_supported();
        let is_paused = self.runtime.is_paused();
        let texture_addable =
            self.runtime.wgs().textures_ref().len() + 1 < self.runtime.max_texture_count() as usize;

        self.runtime.render_with(|device, queue, view| {
            let full_output = self.context.prepare_full_output(&self.window, |ui| {
                let code_theme = CodeTheme::from_memory(ui.ctx());

                let mut layouter = |ui: &egui::Ui, string: &dyn TextBuffer, wrap_width: f32| {
                    let mut layout_job = self.highlighter.highlight(&code_theme, string.as_str());
                    layout_job.wrap.max_width = wrap_width;

                    ui.fonts_mut(|f| f.layout_job(layout_job))
                };

                let is_dark = self.preferences.theme == Theme::Dark;
                if ui.visuals().dark_mode != is_dark {
                    ui.ctx().set_visuals(if is_dark {
                        Visuals::dark()
                    } else {
                        Visuals::light()
                    });
                }

                ui.spacing_mut().button_padding = vec2(4.0, -1.0);

                Panel::top("menu").show(ui, |ui| {
                    MenuBar::new().ui(ui, |ui| {
                        ui.menu_button(fl!("menu_file"), |ui| {
                            if ui
                                .add(Button::new(fl!("menu_new")).shortcut_text(
                                    ui.ctx().format_shortcut(&self.shortcut.file_new),
                                ))
                                .clicked()
                            {
                                let _ = proxy.send_event(UserEvent::NewFile);
                            }

                            if ui
                                .add(Button::new(fl!("menu_open")).shortcut_text(
                                    ui.ctx().format_shortcut(&self.shortcut.file_open),
                                ))
                                .clicked()
                            {
                                let _ = proxy.send_event(UserEvent::OpenFile);
                            }

                            ui.menu_button(fl!("menu_open_examples"), |ui| {
                                if ui.button(Example::Default.description()).clicked() {
                                    let _ =
                                        proxy.send_event(UserEvent::OpenExample(Example::Default));
                                }

                                if ui.button(Example::MouseInput.description()).clicked() {
                                    let _ = proxy
                                        .send_event(UserEvent::OpenExample(Example::MouseInput));
                                }

                                if ui.button(Example::Texture.description()).clicked() {
                                    let _ =
                                        proxy.send_event(UserEvent::OpenExample(Example::Texture));
                                }

                                if ui.button(Example::TwoTexture.description()).clicked() {
                                    let _ = proxy
                                        .send_event(UserEvent::OpenExample(Example::TwoTexture));
                                }
                            });

                            ui.separator();

                            if ui
                                .add(Button::new(fl!("menu_save")).shortcut_text(
                                    ui.ctx().format_shortcut(&self.shortcut.file_save),
                                ))
                                .clicked()
                            {
                                let _ = proxy.send_event(UserEvent::SaveFile);
                            }

                            if ui
                                .add(Button::new(fl!("menu_save_as")).shortcut_text(
                                    ui.ctx().format_shortcut(&self.shortcut.file_save_as),
                                ))
                                .clicked()
                            {
                                let _ = proxy.send_event(UserEvent::SaveFileAs);
                            }

                            ui.separator();

                            if ui
                                .add(Button::new(fl!("menu_quit")).shortcut_text(
                                    ui.ctx().format_shortcut(&self.shortcut.app_quit),
                                ))
                                .clicked()
                            {
                                let _ = proxy.send_event(UserEvent::Quit);
                            }
                        });

                        ui.menu_button(fl!("menu_preferences"), |ui| {
                            ui.menu_button(fl!("menu_languages"), |ui| {
                                ui.set_width(250.0);

                                if ui.button(fl!("menu_language_system")).clicked() {
                                    if let Err(err) = select_system_locales() {
                                        log::error!("Failed to change locale to system: {}", err);
                                    }
                                }

                                ui.separator();

                                for language in LANGUAGES {
                                    if ui
                                        .button(format!("{} [{}]", language.label, language.id))
                                        .clicked()
                                    {
                                        if let Err(err) = select_locales(&[language.id]) {
                                            log::error!(
                                                "Failed to change locale to {}: {}",
                                                language.id,
                                                err
                                            );
                                        }
                                    }
                                }
                            });

                            ui.separator();

                            ui.menu_button(fl!("menu_theme"), |ui| {
                                ui.radio_value(
                                    &mut self.preferences.theme,
                                    Theme::Light,
                                    fl!("menu_theme_light"),
                                );

                                if ui
                                    .radio_value(
                                        &mut self.preferences.theme,
                                        Theme::Dark,
                                        fl!("menu_theme_dark"),
                                    )
                                    .clicked()
                                {}
                            });

                            if ui
                                .checkbox(&mut self.preferences.record_fps, fl!("menu_record_fps"))
                                .clicked()
                            {}
                        });

                        ui.menu_button(fl!("menu_help"), |ui| {
                            if ui.button(fl!("menu_about")).clicked() {
                                let _ = proxy.send_event(UserEvent::OpenAbout);
                            }
                        });
                    });
                });

                Panel::bottom("status").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_height(28.0);

                        if let Some(fps) = self.fps {
                            ui.label(format!("{}fps", fps));

                            ui.separator();
                        }

                        match &self.status {
                            AppStatus::Info(message) => {
                                ui.label(message);
                            }
                            // AppStatus::Warning(message) => {
                            //     ui.colored_label(
                            //         if is_dark {
                            //             Color32::KHAKI
                            //         } else {
                            //             Color32::DARK_RED
                            //         },
                            //         message,
                            //     );
                            // }
                            AppStatus::Error(message) => {
                                ui.colored_label(
                                    if is_dark {
                                        Color32::LIGHT_RED
                                    } else {
                                        Color32::DARK_RED
                                    },
                                    message,
                                );
                            }
                            _ => {}
                        }
                    });
                });

                CentralPanel::default().show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.set_max_width(ui.available_width() / 2.0);

                        if ui
                            .button(icon_to_char(Icon::PlayArrow).to_string())
                            .on_hover_text(fl!("control_compile_run"))
                            .clicked()
                        {
                            let _ = proxy.send_event(UserEvent::RequestRedraw);
                        }
                        if can_capture
                            && ui
                                .button(icon_to_char(Icon::ScreenshotMonitor).to_string())
                                .on_hover_text(fl!("control_capture"))
                                .clicked()
                        {
                            let _ = proxy.send_event(UserEvent::CaptureImage);
                        }

                        ui.separator();

                        if ui
                            .button(icon_to_char(Icon::PlayCircleFilled).to_string())
                            .on_hover_text(fl!("control_restart"))
                            .clicked()
                        {
                            let _ = proxy.send_event(UserEvent::Restart);
                        }
                        if ui
                            .button(
                                icon_to_char(if is_paused {
                                    Icon::ReplayCircleFilled
                                } else {
                                    Icon::PauseCircleFilled
                                })
                                .to_string(),
                            )
                            .on_hover_text(if is_paused {
                                fl!("control_resume")
                            } else {
                                fl!("control_pause")
                            })
                            .clicked()
                        {
                            let _ = proxy.send_event(if is_paused {
                                UserEvent::Resume
                            } else {
                                UserEvent::Pause
                            });
                        }

                        ui.separator();

                        ui.label(format!("{}: ", fl!("edit_name")));
                        ui.text_edit_singleline(&mut self.edit_context.name);
                    });

                    ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                        ui.with_layout(Layout::left_to_right(Align::BOTTOM), |ui| {
                            for (index, texture) in self.textures.iter().enumerate() {
                                ui.add(
                                    ImageUpload::new(Some(texture.id()))
                                        .edit_hint(fl!("edit_change_texture"))
                                        .remove_hint(fl!("edit_remove_texture"))
                                        .on_edit(|| {
                                            let _ =
                                                proxy.send_event(UserEvent::ChangeTexture(index));
                                        })
                                        .on_remove(|| {
                                            let _ =
                                                proxy.send_event(UserEvent::RemoveTexture(index));
                                        }),
                                );
                            }

                            if texture_addable {
                                let resp = ui
                                    .add(ImageUpload::new(None))
                                    .on_hover_text(fl!("edit_add_texture"));

                                if resp.clicked() {
                                    let _ = proxy.send_event(UserEvent::OpenTexture);
                                }
                            }
                        });

                        ScrollArea::vertical().show(ui, |ui| {
                            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                let font_id = code_font();
                                let editor = TextEdit::multiline(&mut self.edit_context.frag)
                                    .code_editor()
                                    .font(font_id.clone())
                                    .desired_width(ui.available_width() / 2.0 - 16.0);

                                let row_height =
                                    ui.ctx().fonts_mut(|fonts| fonts.row_height(&font_id));

                                let editor = editor
                                    .desired_rows((ui.available_height() / row_height) as usize)
                                    .layouter(&mut layouter);
                                editor.show(ui);
                            });
                        });
                    });
                });
            });
            let (pixels_per_point, clipped_primitives) = self
                .context
                .prepare_render_stuff(&self.window, full_output.shapes);

            self.context
                .handle_platform_output(&self.window, full_output.platform_output);

            let screen_descriptor = ScreenDescriptor {
                size_in_pixels: [viewport.width as u32, viewport.height as u32],
                pixels_per_point,
            };

            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("UI Encoder"),
            });

            for (id, delta) in &full_output.textures_delta.set {
                self.ui_renderer
                    .update_texture(device, queue, *id, delta.first().unwrap());
            }

            let user_command_buffers = self.ui_renderer.update_buffers(
                device,
                queue,
                &mut encoder,
                &clipped_primitives,
                &screen_descriptor,
            );

            {
                let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Egui Main Render Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });

                render_pass.set_viewport(
                    viewport.x,
                    viewport.y,
                    viewport.width,
                    viewport.height,
                    viewport.min_depth,
                    viewport.max_depth,
                );

                self.ui_renderer.render(
                    &mut render_pass.forget_lifetime(),
                    &clipped_primitives,
                    &screen_descriptor,
                );
            }

            for id in &full_output.textures_delta.free {
                self.ui_renderer.free_texture(id);
            }

            queue.submit(user_command_buffers.into_iter().chain([encoder.finish()]));

            Ok(())
        })?;

        self.runtime.frame_finish()
    }

    fn reset_textures(&mut self) {
        self.textures.clear();
    }

    fn save_file(&mut self) -> Option<String> {
        self.save_file_impl(false)
    }

    fn save_file_as(&mut self) -> Option<String> {
        self.save_file_impl(true)
    }

    fn save_file_impl(&mut self, save_as: bool) -> Option<String> {
        self.runtime.set_wgs_frag(&self.edit_context.frag);
        self.runtime.set_wgs_name(&self.edit_context.name);

        let wgs = self.runtime.wgs();

        if save_as {
            // Save as.
            {
                let path = create_file(&format!(
                    "{}.{}",
                    wgs.name().to_ascii_lowercase().replace(" ", "_"),
                    wgs_core::EXTENSION
                ))?;
                self.wgs_path = Some(path);
                // Early return when cancelled.
            }
        // Never been saved before.
        } else if self.wgs_path.is_none() {
            self.wgs_path = create_file(&format!(
                "{}.{}",
                self.runtime
                    .wgs()
                    .name()
                    .to_ascii_lowercase()
                    .replace(" ", "_"),
                wgs_core::EXTENSION
            ));
        }

        if self.wgs_path.is_some() {
            save_wgs(self.wgs_path.as_ref().unwrap(), wgs);

            self.change_status(AppStatus::Info(fl!("status_save_ok")));

            Some(self.format_title())
        } else {
            None
        }
    }
}

fn load_wgs_from_buffer(buffer: &[u8]) -> Result<WgsData> {
    Ok(WgsData::load(&mut Cursor::new(&buffer))?)
}

fn load_wgs_from_file<P>(path: P) -> Result<WgsData>
where
    P: AsRef<Path>,
{
    load_wgs_from_buffer(&read(&path)?)
}

fn on_image_captured(width: u32, height: u32, buffer: Vec<u8>, filename: &str) {
    if let Some(path) = create_file(filename) {
        match image::save_buffer(&path, &buffer, width, height, ColorType::Rgba8) {
            Ok(()) => log::info!("Saving image file: {:?}", path),
            Err(err) => log::error!("Failed to save image: {}", err),
        }
    }
}

fn open_image<P>(path: P) -> Result<(u32, u32, Vec<u8>)>
where
    P: AsRef<Path>,
{
    let image = image::open(path)?;

    let image = image.into_rgba8();

    let width = image.width();
    if width > 2048 {
        bail!("Width larger than 2048");
    }

    let height = image.height();
    if height > 2048 {
        bail!("Height larger than 2048");
    }

    let data = image.into_vec();

    Ok((width, height, data))
}

fn save_wgs<P>(path: P, wgs: &WgsData)
where
    P: AsRef<Path>,
{
    let mut writer = Cursor::new(vec![]);
    wgs.save(&mut writer).unwrap();

    write_file(&path, writer.into_inner());

    log::info!("Saving wgs file: {:?}", path.as_ref());
}

fn try_resize_window(window: &Window) {
    if let Some(monitor) = window.current_monitor() {
        let monitor_size = monitor.size();
        let outer_size = window.outer_size();

        if monitor_size.width <= outer_size.width || monitor_size.height <= outer_size.height {
            window.set_maximized(true);
        }
    }
}
