use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui::{Response, RichText, Sense, Ui, Widget, pos2};
use epaint::{CornerRadius, vec2};

use crate::app_desktop_main_window_state::AppDesktopMainWindowState;
use crate::ui::theme::AppDesktopTheme;

#[derive(Clone)]
pub struct AppDesktopMainWindowFooterView {
    theme: AppDesktopTheme,
    main_window_state: Rc<RefCell<AppDesktopMainWindowState>>,
    corner_radius: CornerRadius,
    height: f32,
}

impl AppDesktopMainWindowFooterView {
    pub fn new(
        theme: AppDesktopTheme,
        main_window_state: Rc<RefCell<AppDesktopMainWindowState>>,
        corner_radius: CornerRadius,
        height: f32,
    ) -> Self {
        Self {
            theme,
            main_window_state,
            corner_radius,
            height,
        }
    }

    pub fn get_height(&self) -> f32 {
        self.height
    }
}

impl Widget for AppDesktopMainWindowFooterView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        let (allocated_rectangle, response) = user_interface.allocate_exact_size(vec2(user_interface.available_width(), self.height), Sense::empty());
        user_interface.painter().rect_filled(
            allocated_rectangle,
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: self.corner_radius.sw,
                se: self.corner_radius.se,
            },
            self.theme.border_blue,
        );
        user_interface.painter().line_segment(
            [
                pos2(allocated_rectangle.min.x, allocated_rectangle.min.y + 0.5),
                pos2(allocated_rectangle.max.x, allocated_rectangle.min.y + 0.5),
            ],
            (1.0, self.theme.background_control_primary_dark),
        );

        let builder = eframe::egui::UiBuilder::new()
            .max_rect(allocated_rectangle)
            .layout(eframe::egui::Layout::left_to_right(eframe::egui::Align::Center));
        let mut child_user_interface = user_interface.new_child(builder);
        child_user_interface.add_space(6.0);
        let main_window_state = self.main_window_state.borrow();
        child_user_interface.small(
            RichText::new(main_window_state.status_line())
                .font(self.theme.font_library.font_noto_sans.font_small.clone())
                .color(self.theme.foreground),
        );
        child_user_interface.label(RichText::new("|").color(self.theme.background_control_primary_dark));
        child_user_interface.small(
            RichText::new(main_window_state.active_staged_selection_summary_line(main_window_state.active_staged_selection_source()))
                .font(self.theme.font_library.font_noto_sans.font_small.clone())
                .color(self.theme.foreground),
        );

        response
    }
}
