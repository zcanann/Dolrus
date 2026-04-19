use crate::app_context::AppContext;
use eframe::egui::{Align2, Response, Sense, Ui, Widget, pos2};
use epaint::{CornerRadius, vec2};
use std::sync::Arc;

#[derive(Clone)]
pub struct MainFooterView {
    app_context: Arc<AppContext>,
    corner_radius: CornerRadius,
    height: f32,
}

impl MainFooterView {
    pub fn new(
        app_context: Arc<AppContext>,
        corner_radius: CornerRadius,
        height: f32,
    ) -> Self {
        Self {
            app_context,
            corner_radius,
            height,
        }
    }

    pub fn get_height(&self) -> f32 {
        self.height
    }
}

impl Widget for MainFooterView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        let (allocated_size_rectangle, response) =
            user_interface.allocate_exact_size(vec2(user_interface.available_size().x.max(1.0), self.height), Sense::empty());
        let theme = &self.app_context.theme;

        user_interface.painter().rect_filled(
            allocated_size_rectangle,
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: self.corner_radius.sw,
                se: self.corner_radius.se,
            },
            theme.border_blue,
        );

        if let Ok(desktop_app_state) = self.app_context.desktop_app_state.read() {
            let summary = format!(
                "{} entries  |  {}",
                desktop_app_state.game_library_entries().len(),
                desktop_app_state.settings().game_library_path
            );
            user_interface.painter().text(
                pos2(allocated_size_rectangle.min.x + 8.0, allocated_size_rectangle.center().y),
                Align2::LEFT_CENTER,
                summary,
                theme.font_library.font_noto_sans.font_small.clone(),
                theme.foreground,
            );
        }

        response
    }
}
