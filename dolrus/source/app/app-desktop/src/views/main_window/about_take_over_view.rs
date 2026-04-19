use crate::app_context::AppContext;
use crate::ui::widgets::controls::button::Button as ThemeButton;
use eframe::egui::{Align, Frame, Layout, Margin, RichText, Sense, Stroke, Ui, UiBuilder, vec2};
use epaint::{Color32, CornerRadius, Rect, pos2};
use std::sync::Arc;

pub struct AboutTakeOverView {
    app_context: Arc<AppContext>,
}

pub struct AboutTakeOverViewResponse {
    pub should_close: bool,
}

impl AboutTakeOverView {
    const PRODUCT_NAME: &'static str = "Dolrus";
    const CARD_MAX_WIDTH: f32 = 560.0;
    const CARD_MIN_WIDTH: f32 = 360.0;
    const CARD_INNER_MARGIN: f32 = 24.0;
    const LOGO_SIZE: f32 = 84.0;

    pub fn new(app_context: Arc<AppContext>) -> Self {
        Self { app_context }
    }

    pub fn show(
        self,
        user_interface: &mut Ui,
    ) -> AboutTakeOverViewResponse {
        let theme = &self.app_context.theme;
        let available_size = user_interface.available_size();
        let (take_over_rectangle, _) = user_interface.allocate_exact_size(available_size, Sense::hover());
        let mut take_over_user_interface = user_interface.new_child(
            UiBuilder::new()
                .max_rect(take_over_rectangle)
                .layout(Layout::top_down(Align::Min)),
        );
        let available_rectangle = take_over_user_interface.max_rect();
        let mut should_close = false;

        take_over_user_interface
            .painter()
            .rect_filled(available_rectangle, CornerRadius::ZERO, theme.background_panel);

        if take_over_user_interface.input(|input_state| input_state.key_pressed(eframe::egui::Key::Escape)) {
            should_close = true;
        }

        let card_width = (available_rectangle.width() - 48.0)
            .clamp(Self::CARD_MIN_WIDTH, Self::CARD_MAX_WIDTH)
            .min(available_rectangle.width().max(0.0));
        let horizontal_padding = ((available_rectangle.width() - card_width) * 0.5).max(0.0);

        take_over_user_interface.add_space(((available_rectangle.height() - 360.0) * 0.5).max(24.0));
        take_over_user_interface.horizontal(|user_interface| {
            user_interface.add_space(horizontal_padding);
            user_interface.allocate_ui(vec2(card_width, 0.0), |user_interface| {
                Frame::new()
                    .fill(theme.background_primary)
                    .stroke(Stroke::new(1.0, theme.background_control_secondary))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(Self::CARD_INNER_MARGIN as i8))
                    .show(user_interface, |user_interface| {
                        user_interface.with_layout(Layout::top_down(Align::Center), |user_interface| {
                            let logo_rectangle = user_interface
                                .allocate_exact_size(vec2(Self::LOGO_SIZE, Self::LOGO_SIZE), eframe::egui::Sense::hover())
                                .0;
                            user_interface.painter().image(
                                theme.icon_library.icon_handle_logo.id(),
                                logo_rectangle,
                                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );

                            user_interface.add_space(14.0);
                            user_interface.label(
                                RichText::new(Self::PRODUCT_NAME)
                                    .font(theme.font_library.font_noto_sans.font_window_title.clone())
                                    .color(theme.foreground),
                            );
                            user_interface.add_space(4.0);
                            user_interface.label(
                                RichText::new("Desktop workspace for game library browsing and emulator bring-up.")
                                    .font(theme.font_library.font_noto_sans.font_normal.clone())
                                    .color(theme.foreground),
                            );
                            user_interface.add_space(18.0);
                            user_interface.label(
                                RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION")))
                                    .font(theme.font_library.font_ubuntu_mono_bold.font_normal.clone())
                                    .color(theme.foreground),
                            );
                            user_interface.label(
                                RichText::new(format!("Platform {} / {}", std::env::consts::OS, std::env::consts::ARCH))
                                    .font(theme.font_library.font_ubuntu_mono_bold.font_normal.clone())
                                    .color(theme.foreground),
                            );

                            user_interface.add_space(24.0);
                            let close_response = user_interface.add_sized(
                                [128.0, 28.0],
                                ThemeButton::new_from_theme(theme)
                                    .background_color(theme.background_control_secondary)
                                    .border_color(theme.background_control_secondary_dark),
                            );

                            if close_response.clicked() {
                                should_close = true;
                            }

                            user_interface.painter().text(
                                close_response.rect.center(),
                                eframe::egui::Align2::CENTER_CENTER,
                                "Close",
                                theme.font_library.font_noto_sans.font_normal.clone(),
                                theme.foreground,
                            );
                        });
                    });
            });
        });

        AboutTakeOverViewResponse { should_close }
    }
}
