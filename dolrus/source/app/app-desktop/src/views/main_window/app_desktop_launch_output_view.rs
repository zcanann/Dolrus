use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui::{Response, Ui, Widget};

use crate::app_desktop_main_window_state::AppDesktopMainWindowState;

#[derive(Clone)]
pub struct AppDesktopLaunchOutputView {
    main_window_state: Rc<RefCell<AppDesktopMainWindowState>>,
}

impl AppDesktopLaunchOutputView {
    pub const WINDOW_ID: &'static str = "window_launch_output";

    pub fn new(main_window_state: Rc<RefCell<AppDesktopMainWindowState>>) -> Self {
        Self { main_window_state }
    }
}

impl Widget for AppDesktopLaunchOutputView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        self.main_window_state
            .borrow()
            .show_launch_output_contents(user_interface);
        user_interface.response()
    }
}
