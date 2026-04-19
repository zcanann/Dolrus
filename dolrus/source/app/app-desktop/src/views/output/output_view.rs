use crate::app_context::AppContext;
use eframe::egui::{Align, Layout, Response, RichText, ScrollArea, Ui, UiBuilder, Widget};
use epaint::Vec2;
use std::sync::Arc;

#[derive(Clone)]
pub struct OutputView {
    app_context: Arc<AppContext>,
}

impl OutputView {
    pub const WINDOW_ID: &'static str = "window_output";

    pub fn new(app_context: Arc<AppContext>) -> Self {
        Self { app_context }
    }
}

impl Widget for OutputView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        let theme = &self.app_context.theme;

        user_interface
            .allocate_ui_with_layout(user_interface.available_size(), Layout::top_down(Align::Min), |user_interface| {
                if let Ok(desktop_app_state) = self.app_context.desktop_app_state.read() {
                    let outer_rectangle = user_interface.available_rect_before_wrap();
                    let inset_amount = Vec2::new(8.0, 4.0);
                    let inner_rectangle = outer_rectangle.shrink2(inset_amount);
                    let builder = UiBuilder::new()
                        .max_rect(inner_rectangle)
                        .layout(Layout::top_down(Align::Min));
                    let mut inner_user_interface = user_interface.new_child(builder);

                    ScrollArea::vertical()
                        .id_salt("output")
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show(&mut inner_user_interface, |inner_user_interface| {
                            for log_message in desktop_app_state.output_entries() {
                                inner_user_interface.label(
                                    RichText::new(&log_message.message)
                                        .color(theme.foreground)
                                        .font(theme.font_library.font_noto_sans.font_normal.clone()),
                                );
                            }
                        });
                }
            })
            .response
    }
}
