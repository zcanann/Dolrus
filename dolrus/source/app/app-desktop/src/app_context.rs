use crate::{models::docking::docking_manager::DockingManager, ui::theme::Theme};
use eframe::egui::Context;
use std::sync::{Arc, RwLock};

/// Contains commonly used state shared between most widgets.
#[derive(Clone)]
pub struct AppContext {
    pub context: Context,
    pub theme: Arc<Theme>,
    pub docking_manager: Arc<RwLock<DockingManager>>,
}

impl AppContext {
    pub fn new(
        context: Context,
        theme: Arc<Theme>,
        docking_manager: Arc<RwLock<DockingManager>>,
    ) -> Self {
        Self {
            context,
            theme,
            docking_manager,
        }
    }
}
