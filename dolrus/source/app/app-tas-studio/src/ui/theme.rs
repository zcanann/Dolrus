use crate::ui::{fonts::font_library::FontLibrary, icon_library::IconLibrary};
use eframe::egui::{Color32, Context};

pub struct Theme {
    pub icon_library: IconLibrary,
    pub font_library: FontLibrary,

    // Core colors.
    pub border_blue: Color32,
    pub background_primary: Color32,
    pub background_panel: Color32,
    pub background_control: Color32,
    pub foreground: Color32,
    pub submenu_border: Color32,
    pub selected_background: Color32,
    pub selected_border: Color32,

    // Control backgrounds.
    pub background_control_primary_light: Color32,
    pub background_control_primary: Color32,
    pub background_control_primary_dark: Color32,
    pub background_control_secondary: Color32,
    pub background_control_secondary_dark: Color32,

    // Interaction colors.
    pub hover_tint: Color32,
    pub pressed_tint: Color32,
}

impl Theme {
    pub fn new(context: &Context) -> Self {
        Self {
            icon_library: IconLibrary::new(context),
            font_library: FontLibrary::new(context),

            // Core colors.
            border_blue: Color32::from_rgb(0x00, 0x7A, 0xCC),
            background_primary: Color32::from_rgb(0x33, 0x33, 0x33),
            background_panel: Color32::from_rgb(0x27, 0x27, 0x27),
            background_control: Color32::from_rgb(0x44, 0x44, 0x44),
            foreground: Color32::WHITE,
            submenu_border: Color32::from_rgb(0x7F, 0x7F, 0x7F),
            selected_background: Color32::from_rgba_unmultiplied(0x26, 0xA0, 0xDA, 0x3D),
            selected_border: Color32::from_rgb(0x26, 0xA0, 0xDA),

            // Control backgrounds.
            background_control_primary_light: Color32::from_rgb(0x3D, 0x69, 0x9C),
            background_control_primary: Color32::from_rgb(0x1E, 0x54, 0x92),
            background_control_primary_dark: Color32::from_rgb(0x06, 0x1E, 0x3E),
            background_control_secondary: Color32::from_rgb(0x43, 0x4E, 0x51),
            background_control_secondary_dark: Color32::from_rgb(0x1F, 0x25, 0x26),

            // Interaction colors.
            hover_tint: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x10),
            pressed_tint: Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 0x20),
        }
    }
}
