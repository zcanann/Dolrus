use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui::{Response, Ui, Widget};

use crate::app_desktop_main_window_state::AppDesktopMainWindowState;

#[derive(Clone)]
pub struct AppDesktopGcWiiDiagnosticsView {
    main_window_state: Rc<RefCell<AppDesktopMainWindowState>>,
}

impl AppDesktopGcWiiDiagnosticsView {
    pub const WINDOW_ID: &'static str = "window_gc_wii_diagnostics";

    pub fn new(main_window_state: Rc<RefCell<AppDesktopMainWindowState>>) -> Self {
        Self { main_window_state }
    }
}

impl Widget for AppDesktopGcWiiDiagnosticsView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        let context = user_interface.ctx().clone();
        self.main_window_state
            .borrow_mut()
            .show_gc_wii_diagnostics_contents(user_interface, &context);
        user_interface.response()
    }
}
