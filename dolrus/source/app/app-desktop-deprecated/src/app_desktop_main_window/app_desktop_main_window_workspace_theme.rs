use eframe::egui::Color32;

#[derive(Clone, Copy)]
pub(crate) struct AppDesktopWorkspaceTheme {
    pub(crate) border_blue: Color32,
    pub(crate) background_primary: Color32,
    pub(crate) background_panel: Color32,
    pub(crate) background_control_primary: Color32,
    pub(crate) background_control_primary_dark: Color32,
    pub(crate) background_control_secondary_dark: Color32,
    pub(crate) foreground: Color32,
    pub(crate) foreground_preview: Color32,
    pub(crate) selected_background: Color32,
    pub(crate) selected_border: Color32,
    pub(crate) danger: Color32,
    pub(crate) hover_tint: Color32,
    pub(crate) pressed_tint: Color32,
}

impl Default for AppDesktopWorkspaceTheme {
    fn default() -> Self {
        Self {
            border_blue: Color32::from_rgb(0x00, 0x7A, 0xCC),
            background_primary: Color32::from_rgb(0x2B, 0x2B, 0x2B),
            background_panel: Color32::from_rgb(0x1F, 0x22, 0x25),
            background_control_primary: Color32::from_rgb(0x1E, 0x54, 0x92),
            background_control_primary_dark: Color32::from_rgb(0x0A, 0x25, 0x48),
            background_control_secondary_dark: Color32::from_rgb(0x27, 0x2C, 0x2F),
            foreground: Color32::WHITE,
            foreground_preview: Color32::from_rgb(0xC1, 0xC6, 0xCA),
            selected_background: Color32::from_rgba_unmultiplied(0x26, 0xA0, 0xDA, 0x52),
            selected_border: Color32::from_rgb(0x26, 0xA0, 0xDA),
            danger: Color32::from_rgb(0xE7, 0x20, 0x20),
            hover_tint: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x18),
            pressed_tint: Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 0x2E),
        }
    }
}
