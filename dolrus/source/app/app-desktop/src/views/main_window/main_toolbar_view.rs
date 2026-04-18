use crate::models::toolbar::toolbar_data::ToolbarData;
use crate::models::toolbar::toolbar_header_item_data::ToolbarHeaderItemData;
use crate::models::toolbar::toolbar_menu_item_data::ToolbarMenuItemData;
use crate::ui::widgets::controls::toolbar_menu::toolbar_view::ToolbarView;
use crate::{app_context::AppContext, models::docking::settings::dockable_window_settings::DockSettingsConfig};
#[cfg(feature = "gc-wii")]
use app_desktop_deprecated::AppDesktopGcWiiDiagnosticsView;
use app_desktop_deprecated::{
    AppDesktopCaptureView, AppDesktopGameLibraryView, AppDesktopLaunchOutputView, AppDesktopLaunchPlanView, AppDesktopMainWindowState,
    AppDesktopStagedSessionsView,
};
use eframe::egui::viewport::ViewportCommand;
use eframe::egui::{Response, Ui, Widget};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, RwLock};

#[derive(Clone)]
pub struct MainToolbarView {
    app_context: Arc<AppContext>,
    main_window_state: Rc<RefCell<AppDesktopMainWindowState>>,
    menu_toolbar_data: Arc<RwLock<ToolbarData>>,
}

impl MainToolbarView {
    pub const ACTION_ID_EXIT: &'static str = "exit";
    pub const ACTION_ID_REFRESH_LIBRARY: &'static str = "refresh_library";
    pub const ACTION_ID_PICK_ROM_FILES: &'static str = "pick_rom_files";
    pub const ACTION_ID_RESET_LAYOUT: &'static str = "layout_reset";
    pub const ACTION_ID_SET_REPO_ACTIVE: &'static str = "queue_repo_active";
    pub const ACTION_ID_SET_PICKED_ACTIVE: &'static str = "queue_picked_active";
    pub const ACTION_ID_SELECT_ALL_REPO_ROMS: &'static str = "queue_select_all_repo_roms";
    pub const ACTION_ID_CLEAR_REPO_SELECTION: &'static str = "queue_clear_repo";
    pub const ACTION_ID_CLEAR_PICKED_FILES: &'static str = "queue_clear_picked";
    pub const ACTION_ID_OPEN_ACTIVE_SELECTION: &'static str = "launch_active_queue";
    pub const ACTION_ID_OPEN_REPO_SELECTION: &'static str = "launch_repo_queue";
    pub const ACTION_ID_OPEN_PICKED_FILES: &'static str = "launch_picked_files";

    pub fn new(
        app_context: Arc<AppContext>,
        main_window_state: Rc<RefCell<AppDesktopMainWindowState>>,
    ) -> Self {
        let docking_manager_for_game_library = app_context.docking_manager.clone();
        let docking_manager_for_staging = app_context.docking_manager.clone();
        let docking_manager_for_capture = app_context.docking_manager.clone();
        let docking_manager_for_launch_plan = app_context.docking_manager.clone();
        let docking_manager_for_output = app_context.docking_manager.clone();
        #[cfg(feature = "gc-wii")]
        let docking_manager_for_gc_wii_diagnostics = app_context.docking_manager.clone();

        let menus = vec![
            ToolbarHeaderItemData {
                header: "File".into(),
                items: vec![
                    ToolbarMenuItemData::new(Self::ACTION_ID_REFRESH_LIBRARY, "Refresh Game Library", None),
                    ToolbarMenuItemData::new(Self::ACTION_ID_PICK_ROM_FILES, "Browse For ROM Files", None),
                    ToolbarMenuItemData::new(Self::ACTION_ID_EXIT, "Exit Dolrus", None).with_separator(),
                ]
                .into(),
            },
            ToolbarHeaderItemData {
                header: "View".into(),
                items: vec![
                    ToolbarMenuItemData::new(Self::ACTION_ID_RESET_LAYOUT, "Reset Layout", None).with_separator(),
                    ToolbarMenuItemData::new(
                        AppDesktopGameLibraryView::WINDOW_ID,
                        "Game Library",
                        Some(Box::new(move || {
                            if let Ok(docking_manager) = docking_manager_for_game_library.read() {
                                if let Some(docked_node) = docking_manager.get_node_by_id(AppDesktopGameLibraryView::WINDOW_ID) {
                                    return Some(docked_node.is_visible());
                                }
                            }

                            None
                        })),
                    ),
                    ToolbarMenuItemData::new(
                        AppDesktopStagedSessionsView::WINDOW_ID,
                        "Selection",
                        Some(Box::new(move || {
                            if let Ok(docking_manager) = docking_manager_for_staging.read() {
                                if let Some(docked_node) = docking_manager.get_node_by_id(AppDesktopStagedSessionsView::WINDOW_ID) {
                                    return Some(docked_node.is_visible());
                                }
                            }

                            None
                        })),
                    ),
                    ToolbarMenuItemData::new(
                        AppDesktopCaptureView::WINDOW_ID,
                        "Screen",
                        Some(Box::new(move || {
                            if let Ok(docking_manager) = docking_manager_for_capture.read() {
                                if let Some(docked_node) = docking_manager.get_node_by_id(AppDesktopCaptureView::WINDOW_ID) {
                                    return Some(docked_node.is_visible());
                                }
                            }

                            None
                        })),
                    ),
                    ToolbarMenuItemData::new(
                        AppDesktopLaunchPlanView::WINDOW_ID,
                        "Launch",
                        Some(Box::new(move || {
                            if let Ok(docking_manager) = docking_manager_for_launch_plan.read() {
                                if let Some(docked_node) = docking_manager.get_node_by_id(AppDesktopLaunchPlanView::WINDOW_ID) {
                                    return Some(docked_node.is_visible());
                                }
                            }

                            None
                        })),
                    ),
                    ToolbarMenuItemData::new(
                        AppDesktopLaunchOutputView::WINDOW_ID,
                        "Output",
                        Some(Box::new(move || {
                            if let Ok(docking_manager) = docking_manager_for_output.read() {
                                if let Some(docked_node) = docking_manager.get_node_by_id(AppDesktopLaunchOutputView::WINDOW_ID) {
                                    return Some(docked_node.is_visible());
                                }
                            }

                            None
                        })),
                    ),
                    #[cfg(feature = "gc-wii")]
                    ToolbarMenuItemData::new(
                        AppDesktopGcWiiDiagnosticsView::WINDOW_ID,
                        "GC/Wii Diagnostics",
                        Some(Box::new(move || {
                            if let Ok(docking_manager) = docking_manager_for_gc_wii_diagnostics.read() {
                                if let Some(docked_node) = docking_manager.get_node_by_id(AppDesktopGcWiiDiagnosticsView::WINDOW_ID) {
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
                header: "Launch".into(),
                items: vec![
                    ToolbarMenuItemData::new(Self::ACTION_ID_SET_REPO_ACTIVE, "Use Game Library", None),
                    ToolbarMenuItemData::new(Self::ACTION_ID_SET_PICKED_ACTIVE, "Use Picked Files", None),
                    ToolbarMenuItemData::new(Self::ACTION_ID_SELECT_ALL_REPO_ROMS, "Select All Game Library Games", None).with_separator(),
                    ToolbarMenuItemData::new(Self::ACTION_ID_CLEAR_REPO_SELECTION, "Clear Game Library Selection", None),
                    ToolbarMenuItemData::new(Self::ACTION_ID_CLEAR_PICKED_FILES, "Clear Picked Files", None).with_separator(),
                    ToolbarMenuItemData::new(Self::ACTION_ID_OPEN_ACTIVE_SELECTION, "Launch Current Selection", None),
                    ToolbarMenuItemData::new(Self::ACTION_ID_OPEN_REPO_SELECTION, "Launch Game Library Selection", None),
                    ToolbarMenuItemData::new(Self::ACTION_ID_OPEN_PICKED_FILES, "Launch Picked Files", None),
                ]
                .into(),
            },
        ]
        .into();

        let menu_toolbar_data = Arc::new(RwLock::new(ToolbarData { menus }));

        Self {
            app_context,
            main_window_state,
            menu_toolbar_data,
        }
    }
}

impl Widget for MainToolbarView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        let app_context = self.app_context.clone();
        let main_window_state = self.main_window_state.clone();
        let callback = &move |selected_id| match selected_id {
            Self::ACTION_ID_EXIT => {
                app_context.context.send_viewport_cmd(ViewportCommand::Close);
            }
            Self::ACTION_ID_REFRESH_LIBRARY => {
                #[cfg(feature = "gc-wii")]
                main_window_state
                    .borrow_mut()
                    .refresh_all_browse_catalogs_or_record_errors();
                #[cfg(not(feature = "gc-wii"))]
                main_window_state
                    .borrow_mut()
                    .refresh_browse_catalog_or_record_error();
            }
            Self::ACTION_ID_PICK_ROM_FILES => {
                main_window_state.borrow_mut().pick_direct_rom_file_selection();
            }
            Self::ACTION_ID_RESET_LAYOUT => {
                if let Ok(mut docking_manager) = app_context.docking_manager.write() {
                    docking_manager.set_root(DockSettingsConfig::get_default_layout());
                }
            }
            Self::ACTION_ID_SET_REPO_ACTIVE => {
                main_window_state.borrow_mut().make_repo_selection_active();
            }
            Self::ACTION_ID_SET_PICKED_ACTIVE => {
                main_window_state.borrow_mut().make_direct_selection_active();
            }
            Self::ACTION_ID_SELECT_ALL_REPO_ROMS => {
                main_window_state.borrow_mut().select_all_repo_roms();
            }
            Self::ACTION_ID_CLEAR_REPO_SELECTION => {
                main_window_state.borrow_mut().clear_selected_repo_roms();
            }
            Self::ACTION_ID_CLEAR_PICKED_FILES => {
                main_window_state.borrow_mut().clear_selected_direct_rom_files();
            }
            Self::ACTION_ID_OPEN_ACTIVE_SELECTION => {
                main_window_state.borrow_mut().launch_active_staged_selection();
            }
            Self::ACTION_ID_OPEN_REPO_SELECTION => {
                main_window_state.borrow_mut().launch_selected_repo_roms();
            }
            Self::ACTION_ID_OPEN_PICKED_FILES => {
                main_window_state
                    .borrow_mut()
                    .launch_selected_direct_rom_files();
            }
            AppDesktopGameLibraryView::WINDOW_ID
            | AppDesktopStagedSessionsView::WINDOW_ID
            | AppDesktopCaptureView::WINDOW_ID
            | AppDesktopLaunchPlanView::WINDOW_ID
            | AppDesktopLaunchOutputView::WINDOW_ID => {
                if let Ok(mut docking_manager) = app_context.docking_manager.write() {
                    if let Some(docked_node) = docking_manager.get_node_by_id_mut(selected_id) {
                        docked_node.set_visible(!docked_node.is_visible());
                    }
                }
            }
            #[cfg(feature = "gc-wii")]
            AppDesktopGcWiiDiagnosticsView::WINDOW_ID => {
                if let Ok(mut docking_manager) = app_context.docking_manager.write() {
                    if let Some(docked_node) = docking_manager.get_node_by_id_mut(selected_id) {
                        docked_node.set_visible(!docked_node.is_visible());
                    }
                }
            }
            _ => {}
        };

        match self.menu_toolbar_data.read() {
            Ok(menu_toolbar_data) => {
                let bar = ToolbarView::new(self.app_context.clone(), &menu_toolbar_data, callback);
                user_interface.add(bar)
            }
            Err(error) => {
                log::error!("Failed to acquire main toolbar menu data lock: {}", error);
                user_interface.response()
            }
        }
    }
}
