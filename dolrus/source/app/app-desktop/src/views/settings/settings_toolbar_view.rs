use crate::{
    app_context::AppContext,
    ui::{draw::icon_draw::IconDraw, widgets::controls::button::Button},
};
use eframe::egui::{Align, Layout, Response, Sense, Ui, UiBuilder, vec2};
use epaint::{Color32, CornerRadius};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub enum SettingsToolbarAction {
    Save,
    Refresh,
}

#[derive(Clone)]
pub struct SettingsToolbarView {
    app_context: Arc<AppContext>,
}

impl SettingsToolbarView {
    pub fn new(app_context: Arc<AppContext>) -> Self {
        Self { app_context }
    }

    fn draw_icon_button(
        user_interface: &mut Ui,
        app_context: &AppContext,
        icon: &eframe::egui::TextureHandle,
        tooltip_text: &str,
    ) -> Response {
        let theme = &app_context.theme;
        let response = user_interface.add_sized(
            vec2(36.0, 28.0),
            Button::new_from_theme(theme)
                .with_tooltip_text(tooltip_text)
                .background_color(Color32::TRANSPARENT),
        );
        IconDraw::draw(user_interface, response.rect, icon);

        response
    }

    pub fn show(
        self,
        user_interface: &mut Ui,
    ) -> Option<SettingsToolbarAction> {
        let theme = &self.app_context.theme;
        let height = 28.0;
        let (allocated_size_rectangle, _) = user_interface.allocate_exact_size(vec2(user_interface.available_width(), height), Sense::empty());

        user_interface
            .painter()
            .rect_filled(allocated_size_rectangle, CornerRadius::ZERO, theme.background_primary);

        let builder = UiBuilder::new()
            .max_rect(allocated_size_rectangle)
            .layout(Layout::left_to_right(Align::Center));
        let mut toolbar_user_interface = user_interface.new_child(builder);
        let mut selected_action = None;

        toolbar_user_interface.with_layout(Layout::left_to_right(Align::Center), |user_interface| {
            let save_response = Self::draw_icon_button(
                user_interface,
                &self.app_context,
                &theme.icon_library.icon_handle_file_system_save,
                "Save settings and refresh the game library.",
            );
            if save_response.clicked() {
                selected_action = Some(SettingsToolbarAction::Save);
            }

            let refresh_response = Self::draw_icon_button(
                user_interface,
                &self.app_context,
                &theme.icon_library.icon_handle_navigation_refresh,
                "Refresh the game library using the current path.",
            );
            if refresh_response.clicked() {
                selected_action = Some(SettingsToolbarAction::Refresh);
            }
        });

        selected_action
    }
}
