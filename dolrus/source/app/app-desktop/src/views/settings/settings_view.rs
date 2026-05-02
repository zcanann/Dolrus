use crate::{
    app_context::AppContext,
    models::desktop::desktop_app_state::{MAX_LIVE_GBA_SESSION_MACHINE_COUNT, MIN_LIVE_GBA_SESSION_MACHINE_COUNT},
    ui::{draw::icon_draw::IconDraw, widgets::controls::button::Button},
    views::settings::settings_toolbar_view::{SettingsToolbarAction, SettingsToolbarView},
};
use eframe::egui::{Align, Color32, DragValue, Layout, Response, RichText, ScrollArea, TextEdit, Ui, Widget, vec2};
use platform_file_dialog::pick_game_library_directory;
use std::sync::Arc;

#[derive(Clone)]
pub struct SettingsView {
    app_context: Arc<AppContext>,
    settings_toolbar_view: SettingsToolbarView,
}

impl SettingsView {
    pub const WINDOW_ID: &'static str = "window_settings";

    pub fn new(app_context: Arc<AppContext>) -> Self {
        let settings_toolbar_view = SettingsToolbarView::new(app_context.clone());

        Self {
            app_context,
            settings_toolbar_view,
        }
    }

    fn browse_for_game_library(&self) {
        let working_directory = std::env::current_dir().unwrap_or_default();

        match pick_game_library_directory(&working_directory) {
            Ok(Some(selected_directory_path)) => {
                if let Ok(mut desktop_app_state) = self.app_context.desktop_app_state.write() {
                    desktop_app_state.set_game_library_path(selected_directory_path.display().to_string());
                }
            }
            Ok(None) => {}
            Err(error) => {
                if let Ok(mut desktop_app_state) = self.app_context.desktop_app_state.write() {
                    desktop_app_state.log_message(format!("Failed to browse for a game library folder: {}", error.message()));
                }
            }
        }
    }
}

impl Widget for SettingsView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        let theme = &self.app_context.theme;

        user_interface
            .allocate_ui_with_layout(user_interface.available_size(), Layout::top_down(Align::Min), |user_interface| {
                if let Some(toolbar_action) = self.settings_toolbar_view.clone().show(user_interface) {
                    if let Ok(mut desktop_app_state) = self.app_context.desktop_app_state.write() {
                        match toolbar_action {
                            SettingsToolbarAction::Save => {
                                desktop_app_state.save_settings_and_refresh();
                            }
                            SettingsToolbarAction::Refresh => {
                                desktop_app_state.refresh_game_library();
                            }
                        }
                    }
                }

                ScrollArea::vertical()
                    .id_salt("settings_view")
                    .auto_shrink([false, false])
                    .show(user_interface, |user_interface| {
                        let (mut game_library_path, mut live_gba_session_machine_count) = match self.app_context.desktop_app_state.read() {
                            Ok(desktop_app_state) => (
                                desktop_app_state.settings().game_library_path.clone(),
                                desktop_app_state.live_gba_session_machine_count() as i64,
                            ),
                            Err(error) => {
                                user_interface.label(
                                    RichText::new(format!("Failed to read settings: {}", error))
                                        .font(theme.font_library.font_noto_sans.font_normal.clone())
                                        .color(theme.foreground),
                                );
                                return;
                            }
                        };

                        user_interface.add_space(8.0);
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(
                                RichText::new("Path")
                                    .font(theme.font_library.font_noto_sans.font_normal.clone())
                                    .color(theme.foreground),
                            );
                            user_interface.add_space(8.0);

                            let text_edit_response = user_interface.add_sized(
                                vec2((user_interface.available_width() - 76.0).max(120.0), 28.0),
                                TextEdit::singleline(&mut game_library_path)
                                    .text_color(theme.foreground)
                                    .font(theme.font_library.font_ubuntu_mono_bold.font_normal.clone()),
                            );

                            if text_edit_response.changed() {
                                if let Ok(mut desktop_app_state) = self.app_context.desktop_app_state.write() {
                                    desktop_app_state.set_game_library_path(game_library_path.clone());
                                }
                            }

                            let browse_response = user_interface.add_sized(
                                vec2(36.0, 28.0),
                                Button::new_from_theme(theme)
                                    .with_tooltip_text("Browse for a game library folder.")
                                    .background_color(Color32::TRANSPARENT),
                            );
                            IconDraw::draw(user_interface, browse_response.rect, &theme.icon_library.icon_handle_file_system_browse_folder);

                            if browse_response.clicked() {
                                self.browse_for_game_library();
                            }
                        });

                        user_interface.add_space(12.0);
                        user_interface.horizontal(|user_interface| {
                            user_interface.label(
                                RichText::new("GBAs")
                                    .font(theme.font_library.font_noto_sans.font_normal.clone())
                                    .color(theme.foreground),
                            );
                            user_interface.add_space(8.0);

                            let machine_count_response = user_interface.add_sized(
                                vec2(72.0, 28.0),
                                DragValue::new(&mut live_gba_session_machine_count)
                                    .range(MIN_LIVE_GBA_SESSION_MACHINE_COUNT as i64..=MAX_LIVE_GBA_SESSION_MACHINE_COUNT as i64)
                                    .speed(1),
                            );

                            if machine_count_response.changed() {
                                if let Ok(mut desktop_app_state) = self.app_context.desktop_app_state.write() {
                                    desktop_app_state.set_live_gba_session_machine_count(live_gba_session_machine_count as usize);
                                }
                            }
                        });
                    });
            })
            .response
    }
}
