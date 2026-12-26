use egui::Theme;

pub struct Preferences {
    pub record_fps: bool,
    pub theme: Theme,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            record_fps: false,
            theme: Theme::Dark,
        }
    }
}
