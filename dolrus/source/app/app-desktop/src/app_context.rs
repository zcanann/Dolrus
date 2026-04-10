use std::sync::{Arc, RwLock};

use eframe::egui::Context;

use crate::models::docking::docking_manager::DockingManager;
use crate::ui::theme::AppDesktopTheme;

#[derive(Clone)]
pub struct AppContext {
    pub context: Context,
    pub theme: Arc<AppDesktopTheme>,
    pub docking_manager: Arc<RwLock<DockingManager>>,
}

impl AppContext {
    pub fn new(
        context: Context,
        theme: Arc<AppDesktopTheme>,
        docking_manager: Arc<RwLock<DockingManager>>,
    ) -> Self {
        Self {
            context,
            theme,
            docking_manager,
        }
    }
}
