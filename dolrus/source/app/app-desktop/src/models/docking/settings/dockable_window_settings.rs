use crate::models::docking::builder::dock_builder::DockBuilder;
use crate::models::docking::hierarchy::dock_node::DockNode;
use crate::models::docking::hierarchy::types::dock_split_direction::DockSplitDirection;
use crate::views::game_library::game_library_view::GameLibraryView;
use crate::views::output::output_view::OutputView;
use crate::views::settings::settings_view::SettingsView;
use crate::views::viewport::viewport_view::ViewportView;
use serde::{Deserialize, Serialize};
use serde_json::to_string_pretty;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::sync::{Arc, RwLock};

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
                0.28,
                DockBuilder::tab_node(GameLibraryView::WINDOW_ID)
                    .push_tab(DockBuilder::window(GameLibraryView::WINDOW_ID))
                    .push_tab(DockBuilder::window(SettingsView::WINDOW_ID)),
            )
            .push_child(
                0.72,
                DockBuilder::split_node(DockSplitDirection::HorizontalDivider)
                    .push_child(0.74, DockBuilder::window(ViewportView::WINDOW_ID))
                    .push_child(0.26, DockBuilder::window(OutputView::WINDOW_ID)),
            )
            .build()
    }

    fn ensure_required_windows_present(&mut self) {
        for required_window in [
            GameLibraryView::WINDOW_ID,
            SettingsView::WINDOW_ID,
            OutputView::WINDOW_ID,
            ViewportView::WINDOW_ID,
        ] {
            if self.dock_root.find_path_to_window_id(required_window).is_none() {
                self.dock_root = Self::get_default_layout();
                break;
            }
        }
    }
}

pub struct DockableWindowSettings {
    config: Arc<RwLock<DockSettingsConfig>>,
    config_file: PathBuf,
}

impl DockableWindowSettings {
    fn new() -> Self {
        let config_file = Self::default_config_path();
        let mut config = if config_file.exists() {
            match fs::read_to_string(&config_file) {
                Ok(json) => serde_json::from_str(&json).unwrap_or_default(),
                Err(_) => DockSettingsConfig::default(),
            }
        } else {
            DockSettingsConfig::default()
        };
        config.ensure_required_windows_present();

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
                let instance = DockableWindowSettings::new();
                INSTANCE = Some(instance);
            });

            #[allow(static_mut_refs)]
            INSTANCE.as_ref().unwrap_unchecked()
        }
    }

    fn default_config_path() -> PathBuf {
        std::env::current_exe()
            .unwrap_or_default()
            .parent()
            .unwrap_or(&Path::new(""))
            .join("docking_settings_v3.json")
    }

    fn save_config() {
        if let Ok(config) = Self::get_instance().config.read() {
            if let Ok(json) = to_string_pretty(&*config) {
                let _ = fs::write(&Self::get_instance().config_file, json);
            }
        }
    }

    pub fn get_full_config() -> &'static Arc<RwLock<DockSettingsConfig>> {
        &Self::get_instance().config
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

#[cfg(test)]
mod tests {
    use super::DockSettingsConfig;
    use crate::views::{
        game_library::game_library_view::GameLibraryView, output::output_view::OutputView, settings::settings_view::SettingsView,
        viewport::viewport_view::ViewportView,
    };

    #[test]
    fn default_layout_contains_all_required_windows() {
        let dock_root = DockSettingsConfig::get_default_layout();

        assert!(
            dock_root
                .find_path_to_window_id(GameLibraryView::WINDOW_ID)
                .is_some()
        );
        assert!(
            dock_root
                .find_path_to_window_id(SettingsView::WINDOW_ID)
                .is_some()
        );
        assert!(
            dock_root
                .find_path_to_window_id(OutputView::WINDOW_ID)
                .is_some()
        );
        assert!(
            dock_root
                .find_path_to_window_id(ViewportView::WINDOW_ID)
                .is_some()
        );
    }
}
