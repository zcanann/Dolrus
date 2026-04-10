use eframe::egui::{Color32, Context};

use crate::ui::fonts::font_library::FontLibrary;
use crate::ui::icon_library::AppDesktopIconLibrary;

#[derive(Clone)]
pub struct AppDesktopTheme {
    pub font_library: FontLibrary,
    pub icon_library: AppDesktopIconLibrary,
    pub border_blue: Color32,
    pub background_primary: Color32,
    pub background_panel: Color32,
    pub background_control: Color32,
    pub background_control_primary: Color32,
    pub background_control_primary_light: Color32,
    pub background_control_primary_dark: Color32,
    pub background_control_secondary: Color32,
    pub background_control_secondary_dark: Color32,
    pub foreground: Color32,
    pub foreground_preview: Color32,
    pub submenu_border: Color32,
    pub selected_background: Color32,
    pub selected_border: Color32,
    pub hover_tint: Color32,
    pub pressed_tint: Color32,
}

impl AppDesktopTheme {
    pub fn new(context: &Context) -> Self {
        Self {
            font_library: FontLibrary::new(context),
            icon_library: AppDesktopIconLibrary::new(context),
            border_blue: Color32::from_rgb(0x00, 0x7A, 0xCC),
            background_primary: Color32::from_rgb(0x33, 0x33, 0x33),
            background_panel: Color32::from_rgb(0x27, 0x27, 0x27),
            background_control: Color32::from_rgb(0x44, 0x44, 0x44),
            background_control_primary: Color32::from_rgb(0x1E, 0x54, 0x92),
            background_control_primary_light: Color32::from_rgb(0x3D, 0x69, 0x9C),
            background_control_primary_dark: Color32::from_rgb(0x06, 0x1E, 0x3E),
            background_control_secondary: Color32::from_rgb(0x43, 0x4E, 0x51),
            background_control_secondary_dark: Color32::from_rgb(0x1F, 0x25, 0x26),
            foreground: Color32::WHITE,
            foreground_preview: Color32::from_rgb(0xAF, 0xAF, 0xAF),
            submenu_border: Color32::from_rgb(0x7F, 0x7F, 0x7F),
            selected_background: Color32::from_rgba_unmultiplied(0x26, 0xA0, 0xDA, 0x3D),
            selected_border: Color32::from_rgb(0x26, 0xA0, 0xDA),
            hover_tint: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x10),
            pressed_tint: Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 0x20),
        }
    }
}
