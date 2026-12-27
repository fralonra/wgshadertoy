use crate::example::Example;

#[derive(Clone, Debug)]
pub enum AppStatus {
    Idle,
    Info(String),
    // Warning(String),
    Error(String),
}

#[derive(Debug)]
pub enum UserEvent {
    CaptureImage,
    ChangeTexture(usize),
    NewFile,
    OpenAbout,
    OpenExample(Example),
    OpenFile,
    OpenTexture,
    Pause,
    Quit,
    RemoveTexture(usize),
    RequestRedraw,
    Restart,
    Resume,
    SaveFile,
    SaveFileAs,
}
