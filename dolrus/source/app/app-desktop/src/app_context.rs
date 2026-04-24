use crate::{
    models::{
        desktop::{
            desktop_app_state::{DesktopAppState, DesktopLaunchOptions},
            desktop_repaint_signal::DesktopRepaintSignal,
        },
        docking::docking_manager::DockingManager,
    },
    ui::theme::Theme,
};
use eframe::egui::Context;
use std::sync::{Arc, RwLock};

/// Contains commonly used state shared between most widgets.
#[derive(Clone)]
pub struct AppContext {
    pub context: Context,
    pub theme: Arc<Theme>,
    pub docking_manager: Arc<RwLock<DockingManager>>,
    pub desktop_app_state: Arc<RwLock<DesktopAppState>>,
}

impl AppContext {
    pub fn new(
        context: Context,
        theme: Arc<Theme>,
        docking_manager: Arc<RwLock<DockingManager>>,
        launch_options: DesktopLaunchOptions,
    ) -> Self {
        Self {
            context: context.clone(),
            theme,
            docking_manager,
            desktop_app_state: Arc::new(RwLock::new(DesktopAppState::load_with_launch_options(
                DesktopRepaintSignal::from_egui_context(context.clone()),
                launch_options,
            ))),
        }
    }
}
