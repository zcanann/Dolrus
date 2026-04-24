#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DesktopShellBackend {
    Native,
    Egui,
}

impl DesktopShellBackend {
    pub fn parse(shell_name: &str) -> Option<Self> {
        match shell_name {
            "native" => Some(Self::Native),
            "egui" => Some(Self::Egui),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Egui => "egui",
        }
    }

    pub const fn default_for_current_platform() -> Self {
        if cfg!(target_os = "windows") { Self::Native } else { Self::Egui }
    }
}

impl Default for DesktopShellBackend {
    fn default() -> Self {
        Self::default_for_current_platform()
    }
}
