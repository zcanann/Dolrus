use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui::{Response, Ui, Widget};

use crate::app_desktop_main_window_state::AppDesktopMainWindowState;

#[derive(Clone)]
pub struct AppDesktopStagedSessionsView {
    main_window_state: Rc<RefCell<AppDesktopMainWindowState>>,
}

impl AppDesktopStagedSessionsView {
    pub const WINDOW_ID: &'static str = "window_staged_sessions";

    pub fn new(main_window_state: Rc<RefCell<AppDesktopMainWindowState>>) -> Self {
        Self { main_window_state }
    }
}

impl Widget for AppDesktopStagedSessionsView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        self.main_window_state
            .borrow_mut()
            .show_staged_session_contents(user_interface);
        user_interface.response()
    }
}
