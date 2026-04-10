use crate::models::docking::builder::dock_builder::DockBuilder;
use crate::models::docking::hierarchy::dock_node::DockNode;
use crate::models::docking::hierarchy::types::dock_split_direction::DockSplitDirection;
use crate::views::main_window::app_desktop_capture_view::AppDesktopCaptureView;
use crate::views::main_window::app_desktop_game_library_view::AppDesktopGameLibraryView;
use crate::views::main_window::app_desktop_launch_output_view::AppDesktopLaunchOutputView;
use crate::views::main_window::app_desktop_launch_plan_view::AppDesktopLaunchPlanView;
use crate::views::main_window::app_desktop_staged_sessions_view::AppDesktopStagedSessionsView;
use serde::{Deserialize, Serialize};
use serde_json::to_string_pretty;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Once, RwLock};

#[derive(Deserialize, Serialize)]
pub struct DockSettingsConfig {
    pub dock_root: DockNode,
}

impl Default for DockSettingsConfig {
    fn default() -> Self {
        Self {
            dock_root: Self::get_default_layout(),
        }
    }
}

impl DockSettingsConfig {
    pub fn get_default_layout() -> DockNode {
        DockBuilder::split_node(DockSplitDirection::VerticalDivider)
            .push_child(
                0.3,
                DockBuilder::tab_node(AppDesktopGameLibraryView::WINDOW_ID)
                    .push_tab(DockBuilder::window(AppDesktopGameLibraryView::WINDOW_ID))
                    .push_tab(DockBuilder::window(AppDesktopStagedSessionsView::WINDOW_ID)),
            )
            .push_child(
                0.7,
                DockBuilder::split_node(DockSplitDirection::HorizontalDivider)
                    .push_child(0.68, DockBuilder::window(AppDesktopCaptureView::WINDOW_ID))
                    .push_child(
                        0.32,
                        DockBuilder::tab_node(AppDesktopLaunchPlanView::WINDOW_ID)
                            .push_tab(DockBuilder::window(AppDesktopLaunchPlanView::WINDOW_ID))
                            .push_tab(DockBuilder::window(AppDesktopLaunchOutputView::WINDOW_ID)),
                    ),
            )
            .build()
    }
}

pub struct DockableWindowSettings {
    config: Arc<RwLock<DockSettingsConfig>>,
    config_file: PathBuf,
}

impl DockableWindowSettings {
    fn new() -> Self {
        let config_file = Self::default_config_path();
        let config = if config_file.exists() {
            match fs::read_to_string(&config_file) {
                Ok(json) => serde_json::from_str(&json).unwrap_or_default(),
                Err(_) => DockSettingsConfig::default(),
            }
        } else {
            DockSettingsConfig::default()
        };

        Self {
            config: Arc::new(RwLock::new(config)),
            config_file,
        }
    }

    fn get_instance() -> &'static DockableWindowSettings {
        static mut INSTANCE: Option<DockableWindowSettings> = None;
        static ONCE: Once = Once::new();

        unsafe {
            ONCE.call_once(|| {
                INSTANCE = Some(DockableWindowSettings::new());
            });

            #[allow(static_mut_refs)]
            INSTANCE.as_ref().unwrap_unchecked()
        }
    }

    fn default_config_path() -> PathBuf {
        std::env::current_exe()
            .unwrap_or_default()
            .parent()
            .unwrap_or(Path::new(""))
            .join("docking_settings.json")
    }

    fn save_config() {
        if let Ok(config) = Self::get_instance().config.read() {
            if let Ok(json) = to_string_pretty(&*config) {
                let _ = fs::write(&Self::get_instance().config_file, json);
            }
        }
    }

    pub fn get_dock_layout_settings() -> DockNode {
        if let Ok(config) = Self::get_instance().config.read() {
            config.dock_root.clone()
        } else {
            DockNode::default()
        }
    }

    pub fn set_dock_layout_settings(settings: &DockNode) {
        if let Ok(mut config) = Self::get_instance().config.write() {
            config.dock_root = settings.clone();
        }

        Self::save_config();
    }
}
