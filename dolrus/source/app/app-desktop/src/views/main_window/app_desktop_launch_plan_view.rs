use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui::{Response, Ui, Widget};

use crate::app_desktop_main_window_state::AppDesktopMainWindowState;

#[derive(Clone)]
pub struct AppDesktopLaunchPlanView {
    main_window_state: Rc<RefCell<AppDesktopMainWindowState>>,
}

impl AppDesktopLaunchPlanView {
    pub const WINDOW_ID: &'static str = "window_launch_plan";

    pub fn new(main_window_state: Rc<RefCell<AppDesktopMainWindowState>>) -> Self {
        Self { main_window_state }
    }
}

impl Widget for AppDesktopLaunchPlanView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        let context = user_interface.ctx().clone();
        self.main_window_state
            .borrow_mut()
            .show_launch_plan_contents(user_interface, &context);
        user_interface.response()
    }
}
