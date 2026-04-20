use crate::models::toolbar::toolbar_data::ToolbarData;
use crate::models::toolbar::toolbar_header_item_data::ToolbarHeaderItemData;
use crate::models::toolbar::toolbar_menu_item_data::ToolbarMenuItemData;
use crate::ui::widgets::controls::toolbar_menu::toolbar_view::ToolbarView;
use crate::views::game_library::game_library_view::GameLibraryView;
use crate::views::main_window::main_window_take_over_state::MainWindowTakeOverState;
use crate::views::output::output_view::OutputView;
use crate::views::settings::settings_view::SettingsView;
use crate::views::viewport::viewport_view::ViewportView;
use crate::{app_context::AppContext, models::docking::settings::dockable_window_settings::DockSettingsConfig};
use eframe::egui::viewport::ViewportCommand;
use eframe::egui::{Response, Ui, Widget};
use std::sync::{Arc, RwLock};

#[derive(Clone)]
pub struct MainToolbarView {
    app_context: Arc<AppContext>,
    menu_toolbar_data: Arc<RwLock<ToolbarData>>,
    main_window_take_over_state: Arc<RwLock<MainWindowTakeOverState>>,
}

impl MainToolbarView {
    pub const ACTION_ID_EXIT: &'static str = "exit";
    pub const ACTION_ID_REFRESH_GAME_LIBRARY: &'static str = "refresh_game_library";
    pub const ACTION_ID_RESET_LAYOUT: &'static str = "layout_reset";
    pub const ACTION_ID_SHOW_ABOUT: &'static str = "show_about";

    pub fn new(
        app_context: Arc<AppContext>,
        main_window_take_over_state: Arc<RwLock<MainWindowTakeOverState>>,
    ) -> Self {
        let docking_manager_for_game_library = app_context.docking_manager.clone();
        let docking_manager_for_output = app_context.docking_manager.clone();
        let docking_manager_for_settings = app_context.docking_manager.clone();
        let docking_manager_for_viewport = app_context.docking_manager.clone();

        let menus = vec![
            ToolbarHeaderItemData {
                header: "File".into(),
                items: vec![
                    ToolbarMenuItemData::new(Self::ACTION_ID_REFRESH_GAME_LIBRARY, "Refresh Game Library", None),
                    ToolbarMenuItemData::new(Self::ACTION_ID_EXIT, "Exit Dolrus", None).with_separator(),
                ]
                .into(),
            },
            ToolbarHeaderItemData {
                header: "Layout".into(),
                items: vec![ToolbarMenuItemData::new(
                    Self::ACTION_ID_RESET_LAYOUT,
                    "Reset Layout",
                    None,
                )]
                .into(),
            },
            ToolbarHeaderItemData {
                header: "Windows".into(),
                items: vec![
                    ToolbarMenuItemData::new(
                        GameLibraryView::WINDOW_ID,
                        "Game Library",
                        Some(Box::new(move || {
                            if let Ok(docking_manager) = docking_manager_for_game_library.read() {
                                if let Some(docked_node) = docking_manager.get_node_by_id(GameLibraryView::WINDOW_ID) {
                                    return Some(docked_node.is_visible());
                                }
                            }

                            None
                        })),
                    ),
                    ToolbarMenuItemData::new(
                        OutputView::WINDOW_ID,
                        "Output",
                        Some(Box::new(move || {
                            if let Ok(docking_manager) = docking_manager_for_output.read() {
                                if let Some(docked_node) = docking_manager.get_node_by_id(OutputView::WINDOW_ID) {
                                    return Some(docked_node.is_visible());
                                }
                            }

                            None
                        })),
                    ),
                    ToolbarMenuItemData::new(
                        ViewportView::WINDOW_ID,
                        "Viewport",
                        Some(Box::new(move || {
                            if let Ok(docking_manager) = docking_manager_for_viewport.read() {
                                if let Some(docked_node) = docking_manager.get_node_by_id(ViewportView::WINDOW_ID) {
                                    return Some(docked_node.is_visible());
                                }
                            }

                            None
                        })),
                    ),
                    ToolbarMenuItemData::new(
                        SettingsView::WINDOW_ID,
                        "Settings",
                        Some(Box::new(move || {
                            if let Ok(docking_manager) = docking_manager_for_settings.read() {
                                if let Some(docked_node) = docking_manager.get_node_by_id(SettingsView::WINDOW_ID) {
                                    return Some(docked_node.is_visible());
                                }
                            }

                            None
                        })),
                    ),
                ]
                .into(),
            },
            ToolbarHeaderItemData {
                header: "Help".into(),
                items: vec![ToolbarMenuItemData::new(
                    Self::ACTION_ID_SHOW_ABOUT,
                    "About",
                    None,
                )]
                .into(),
            },
        ]
        .into();

        Self {
            app_context,
            menu_toolbar_data: Arc::new(RwLock::new(ToolbarData {
                active_menu: String::new(),
                menus,
            })),
            main_window_take_over_state,
        }
    }
}

impl Widget for MainToolbarView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        let app_context = self.app_context.clone();
        let callback = &move |selected_id| match selected_id {
            Self::ACTION_ID_EXIT => {
                app_context.context.send_viewport_cmd(ViewportCommand::Close);
            }
            Self::ACTION_ID_REFRESH_GAME_LIBRARY => {
                if let Ok(mut desktop_app_state) = app_context.desktop_app_state.write() {
                    desktop_app_state.refresh_game_library();
                }
            }
            Self::ACTION_ID_SHOW_ABOUT => {
                if let Ok(mut main_window_take_over_state) = self.main_window_take_over_state.write() {
                    *main_window_take_over_state = MainWindowTakeOverState::About;
                }
            }
            GameLibraryView::WINDOW_ID | OutputView::WINDOW_ID | SettingsView::WINDOW_ID | ViewportView::WINDOW_ID => {
                if let Ok(mut docking_manager) = app_context.docking_manager.write() {
                    docking_manager.toggle_window_visibility(selected_id);
                }
            }
            Self::ACTION_ID_RESET_LAYOUT => {
                if let Ok(mut docking_manager) = app_context.docking_manager.write() {
                    docking_manager.set_root(DockSettingsConfig::get_default_layout());
                }
            }
            _ => {}
        };

        match self.menu_toolbar_data.read() {
            Ok(menu_toolbar_data) => user_interface.add(ToolbarView::new(self.app_context.clone(), &menu_toolbar_data, callback)),
            Err(_) => user_interface.response(),
        }
    }
}
