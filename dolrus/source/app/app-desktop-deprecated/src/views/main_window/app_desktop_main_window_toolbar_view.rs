use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use eframe::egui::{Align, Align2, Area, Frame, Id, Layout, Order, Rect, Response, RichText, Sense, Stroke, Ui, UiBuilder, Widget, pos2, vec2};
use epaint::{Color32, CornerRadius};

use crate::app_context::AppContext;
use crate::app_desktop_main_window_state::AppDesktopMainWindowState;
use crate::models::docking::settings::dockable_window_settings::DockSettingsConfig;
use crate::ui::draw::icon_draw::IconDraw;
use crate::ui::widgets::controls::button::Button;
use crate::views::main_window::app_desktop_capture_view::AppDesktopCaptureView;
use crate::views::main_window::app_desktop_game_library_view::AppDesktopGameLibraryView;
use crate::views::main_window::app_desktop_launch_output_view::AppDesktopLaunchOutputView;
use crate::views::main_window::app_desktop_launch_plan_view::AppDesktopLaunchPlanView;
use crate::views::main_window::app_desktop_staged_sessions_view::AppDesktopStagedSessionsView;

const HEADER_ROW_HEIGHT: f32 = 32.0;
const HEADER_HORIZONTAL_PADDING: f32 = 8.0;
const MENU_ROW_HEIGHT: f32 = 32.0;
const MENU_TEXT_LEFT_PADDING: f32 = 8.0;
const MENU_CHECKBOX_LEFT_PADDING: f32 = 4.0;
const MENU_CHECKBOX_SIZE: f32 = 18.0;
const ACTION_ROW_HEIGHT: f32 = 40.0;
const ACTION_BUTTON_HORIZONTAL_PADDING: f32 = 14.0;

#[derive(Clone, Copy)]
enum ToolbarAction {
    RefreshLibrary,
    PickRomFiles,
    Exit,
    ResetLayout,
    SetRepoActive,
    SetPickedActive,
    SelectAllRepoRoms,
    ClearRepoSelection,
    ClearPickedFiles,
    OpenActiveSelection,
    OpenRepoSelection,
    OpenPickedFiles,
    ToggleWindow(&'static str),
}

struct ToolbarMenuItem {
    action: ToolbarAction,
    enabled: bool,
    has_separator_before: bool,
    is_checked: Option<bool>,
    label: &'static str,
}

struct ToolbarMenu {
    header: &'static str,
    items: Vec<ToolbarMenuItem>,
}

struct ToolbarQuickAction {
    action: ToolbarAction,
    enabled: bool,
    is_primary: bool,
    label: &'static str,
}

#[derive(Clone)]
pub struct AppDesktopMainWindowToolbarView {
    app_context: Arc<AppContext>,
    main_window_state: Rc<RefCell<AppDesktopMainWindowState>>,
}

impl AppDesktopMainWindowToolbarView {
    pub fn new(
        app_context: Arc<AppContext>,
        main_window_state: Rc<RefCell<AppDesktopMainWindowState>>,
    ) -> Self {
        Self {
            app_context,
            main_window_state,
        }
    }

    fn toggle_window_visibility(
        &self,
        window_id: &str,
    ) {
        if let Ok(mut docking_manager) = self.app_context.docking_manager.write() {
            let next_visibility = docking_manager
                .get_node_by_id(window_id)
                .map(|dock_node| !dock_node.is_visible())
                .unwrap_or(true);
            let _ = docking_manager.set_window_visibility(window_id, next_visibility);
        }
    }

    fn window_is_visible(
        &self,
        window_id: &str,
    ) -> bool {
        self.app_context
            .docking_manager
            .read()
            .ok()
            .and_then(|docking_manager| {
                docking_manager
                    .get_node_by_id(window_id)
                    .map(|dock_node| dock_node.is_visible())
            })
            .unwrap_or(false)
    }

    fn reset_layout(&self) {
        if let Ok(mut docking_manager) = self.app_context.docking_manager.write() {
            docking_manager.set_root(DockSettingsConfig::get_default_layout());
        }
    }

    fn build_menus(&self) -> Vec<ToolbarMenu> {
        let (launch_in_progress, has_repo_selection, has_direct_selection) = {
            let main_window_state = self.main_window_state.borrow();
            (
                main_window_state.launch_in_progress(),
                main_window_state.has_repo_selection(),
                main_window_state.has_direct_selection(),
            )
        };

        vec![
            ToolbarMenu {
                header: "File",
                items: vec![
                    ToolbarMenuItem {
                        action: ToolbarAction::RefreshLibrary,
                        enabled: !launch_in_progress,
                        has_separator_before: false,
                        is_checked: None,
                        label: "Refresh Library",
                    },
                    ToolbarMenuItem {
                        action: ToolbarAction::PickRomFiles,
                        enabled: !launch_in_progress,
                        has_separator_before: false,
                        is_checked: None,
                        label: "Pick ROM Files",
                    },
                    ToolbarMenuItem {
                        action: ToolbarAction::Exit,
                        enabled: true,
                        has_separator_before: true,
                        is_checked: None,
                        label: "Exit Dolrus",
                    },
                ],
            },
            ToolbarMenu {
                header: "Layout",
                items: vec![ToolbarMenuItem {
                    action: ToolbarAction::ResetLayout,
                    enabled: true,
                    has_separator_before: false,
                    is_checked: None,
                    label: "Reset Layout",
                }],
            },
            ToolbarMenu {
                header: "Selection",
                items: vec![
                    ToolbarMenuItem {
                        action: ToolbarAction::SetRepoActive,
                        enabled: !launch_in_progress && has_repo_selection,
                        has_separator_before: false,
                        is_checked: None,
                        label: "Select Repo As Active",
                    },
                    ToolbarMenuItem {
                        action: ToolbarAction::SetPickedActive,
                        enabled: !launch_in_progress && has_direct_selection,
                        has_separator_before: false,
                        is_checked: None,
                        label: "Select Picked Files As Active",
                    },
                    ToolbarMenuItem {
                        action: ToolbarAction::SelectAllRepoRoms,
                        enabled: !launch_in_progress,
                        has_separator_before: true,
                        is_checked: None,
                        label: "Select All Repo ROMs",
                    },
                    ToolbarMenuItem {
                        action: ToolbarAction::ClearRepoSelection,
                        enabled: !launch_in_progress && has_repo_selection,
                        has_separator_before: false,
                        is_checked: None,
                        label: "Clear Repo Selection",
                    },
                    ToolbarMenuItem {
                        action: ToolbarAction::ClearPickedFiles,
                        enabled: !launch_in_progress && has_direct_selection,
                        has_separator_before: false,
                        is_checked: None,
                        label: "Clear Picked Files",
                    },
                ],
            },
            ToolbarMenu {
                header: "Windows",
                items: vec![
                    ToolbarMenuItem {
                        action: ToolbarAction::ToggleWindow(AppDesktopGameLibraryView::WINDOW_ID),
                        enabled: true,
                        has_separator_before: false,
                        is_checked: Some(self.window_is_visible(AppDesktopGameLibraryView::WINDOW_ID)),
                        label: "Game Library",
                    },
                    ToolbarMenuItem {
                        action: ToolbarAction::ToggleWindow(AppDesktopStagedSessionsView::WINDOW_ID),
                        enabled: true,
                        has_separator_before: false,
                        is_checked: Some(self.window_is_visible(AppDesktopStagedSessionsView::WINDOW_ID)),
                        label: "Staging",
                    },
                    ToolbarMenuItem {
                        action: ToolbarAction::ToggleWindow(AppDesktopCaptureView::WINDOW_ID),
                        enabled: true,
                        has_separator_before: false,
                        is_checked: Some(self.window_is_visible(AppDesktopCaptureView::WINDOW_ID)),
                        label: "Capture Viewer",
                    },
                    ToolbarMenuItem {
                        action: ToolbarAction::ToggleWindow(AppDesktopLaunchPlanView::WINDOW_ID),
                        enabled: true,
                        has_separator_before: false,
                        is_checked: Some(self.window_is_visible(AppDesktopLaunchPlanView::WINDOW_ID)),
                        label: "Launch Plan",
                    },
                    ToolbarMenuItem {
                        action: ToolbarAction::ToggleWindow(AppDesktopLaunchOutputView::WINDOW_ID),
                        enabled: true,
                        has_separator_before: false,
                        is_checked: Some(self.window_is_visible(AppDesktopLaunchOutputView::WINDOW_ID)),
                        label: "Launch Output",
                    },
                ],
            },
            ToolbarMenu {
                header: "Launch",
                items: vec![
                    ToolbarMenuItem {
                        action: ToolbarAction::OpenActiveSelection,
                        enabled: !launch_in_progress,
                        has_separator_before: false,
                        is_checked: None,
                        label: "Open Active Selection",
                    },
                    ToolbarMenuItem {
                        action: ToolbarAction::OpenRepoSelection,
                        enabled: !launch_in_progress && has_repo_selection,
                        has_separator_before: false,
                        is_checked: None,
                        label: "Open Repo Selection",
                    },
                    ToolbarMenuItem {
                        action: ToolbarAction::OpenPickedFiles,
                        enabled: !launch_in_progress && has_direct_selection,
                        has_separator_before: false,
                        is_checked: None,
                        label: "Open Picked Files",
                    },
                ],
            },
        ]
    }

    fn build_quick_actions(&self) -> Vec<ToolbarQuickAction> {
        let (launch_in_progress, has_repo_selection, has_direct_selection, has_active_selection) = {
            let main_window_state = self.main_window_state.borrow();
            (
                main_window_state.launch_in_progress(),
                main_window_state.has_repo_selection(),
                main_window_state.has_direct_selection(),
                main_window_state.has_active_selection(),
            )
        };

        vec![
            ToolbarQuickAction {
                action: ToolbarAction::OpenActiveSelection,
                enabled: !launch_in_progress && has_active_selection,
                is_primary: true,
                label: "Open Active",
            },
            ToolbarQuickAction {
                action: ToolbarAction::RefreshLibrary,
                enabled: !launch_in_progress,
                is_primary: false,
                label: "Refresh Library",
            },
            ToolbarQuickAction {
                action: ToolbarAction::PickRomFiles,
                enabled: !launch_in_progress,
                is_primary: false,
                label: "Pick ROM Files",
            },
            ToolbarQuickAction {
                action: ToolbarAction::SetRepoActive,
                enabled: !launch_in_progress && has_repo_selection,
                is_primary: false,
                label: "Make Repo Active",
            },
            ToolbarQuickAction {
                action: ToolbarAction::SetPickedActive,
                enabled: !launch_in_progress && has_direct_selection,
                is_primary: false,
                label: "Make Picked Active",
            },
            ToolbarQuickAction {
                action: ToolbarAction::ResetLayout,
                enabled: true,
                is_primary: false,
                label: "Reset Layout",
            },
        ]
    }

    fn execute_action(
        &self,
        action: ToolbarAction,
    ) {
        match action {
            ToolbarAction::RefreshLibrary => {
                self.main_window_state
                    .borrow_mut()
                    .refresh_browse_catalog_or_record_error();
            }
            ToolbarAction::PickRomFiles => {
                self.main_window_state
                    .borrow_mut()
                    .pick_direct_rom_file_selection();
            }
            ToolbarAction::Exit => {
                self.app_context
                    .context
                    .send_viewport_cmd(eframe::egui::ViewportCommand::Close);
            }
            ToolbarAction::ResetLayout => self.reset_layout(),
            ToolbarAction::SetRepoActive => {
                self.main_window_state.borrow_mut().make_repo_selection_active();
            }
            ToolbarAction::SetPickedActive => {
                self.main_window_state
                    .borrow_mut()
                    .make_direct_selection_active();
            }
            ToolbarAction::SelectAllRepoRoms => {
                self.main_window_state.borrow_mut().select_all_repo_roms();
            }
            ToolbarAction::ClearRepoSelection => {
                self.main_window_state.borrow_mut().clear_selected_repo_roms();
            }
            ToolbarAction::ClearPickedFiles => {
                self.main_window_state
                    .borrow_mut()
                    .clear_selected_direct_rom_files();
            }
            ToolbarAction::OpenActiveSelection => {
                self.main_window_state
                    .borrow_mut()
                    .launch_active_staged_selection();
            }
            ToolbarAction::OpenRepoSelection => {
                self.main_window_state.borrow_mut().launch_selected_repo_roms();
            }
            ToolbarAction::OpenPickedFiles => {
                self.main_window_state
                    .borrow_mut()
                    .launch_selected_direct_rom_files();
            }
            ToolbarAction::ToggleWindow(window_id) => self.toggle_window_visibility(window_id),
        }
    }

    fn show_menu_row(
        &self,
        user_interface: &mut Ui,
    ) {
        let theme = &self.app_context.theme;
        let menus = self.build_menus();
        let open_menu_identifier = Id::new("app_desktop_toolbar_open_menu");
        let mut open_header = user_interface.memory(|memory| memory.data.get_temp::<String>(open_menu_identifier));
        let mut header_rectangles = Vec::with_capacity(menus.len());
        let mut selected_action = None;

        let (allocated_rectangle, _) = user_interface.allocate_exact_size(vec2(user_interface.available_width(), HEADER_ROW_HEIGHT), Sense::hover());
        user_interface
            .painter()
            .rect_filled(allocated_rectangle, CornerRadius::ZERO, theme.background_primary);

        let mut row_user_interface = user_interface.new_child(
            UiBuilder::new()
                .max_rect(allocated_rectangle)
                .layout(Layout::left_to_right(Align::Center)),
        );
        row_user_interface.add_space(4.0);

        for menu in &menus {
            let header_response = draw_toolbar_header_item(
                &self.app_context,
                &mut row_user_interface,
                menu.header,
                open_header.as_deref() == Some(menu.header),
            );

            if header_response.clicked() {
                if open_header.as_deref() == Some(menu.header) {
                    row_user_interface.memory_mut(|memory| memory.data.remove::<String>(open_menu_identifier));
                    open_header = None;
                } else {
                    row_user_interface.memory_mut(|memory| {
                        memory
                            .data
                            .insert_temp(open_menu_identifier, menu.header.to_owned());
                    });
                    open_header = Some(menu.header.to_owned());
                }
            } else if header_response.hovered() && open_header.is_some() && open_header.as_deref() != Some(menu.header) {
                row_user_interface.memory_mut(|memory| {
                    memory
                        .data
                        .insert_temp(open_menu_identifier, menu.header.to_owned());
                });
                open_header = Some(menu.header.to_owned());
            }

            header_rectangles.push((menu.header, header_response.rect));
        }

        if let Some(open_header) = open_header.as_deref() {
            if let Some((_, header_rectangle)) = header_rectangles
                .iter()
                .find(|(header, _)| *header == open_header)
            {
                if let Some(menu) = menus.iter().find(|menu| menu.header == open_header) {
                    selected_action = show_popup_menu(&self.app_context, user_interface, *header_rectangle, menu);
                }
            }
        }

        if let Some(selected_action) = selected_action {
            user_interface.memory_mut(|memory| memory.data.remove::<String>(open_menu_identifier));
            self.execute_action(selected_action);
        } else if user_interface.input(|input| input.pointer.any_click()) {
            let pointer_position = user_interface
                .input(|input| input.pointer.interact_pos())
                .unwrap_or(allocated_rectangle.center());
            let pointer_over_header = header_rectangles
                .iter()
                .any(|(_, header_rectangle)| header_rectangle.contains(pointer_position));

            if !pointer_over_header {
                user_interface.memory_mut(|memory| memory.data.remove::<String>(open_menu_identifier));
            }
        }
    }

    fn show_action_row(
        &self,
        user_interface: &mut Ui,
    ) {
        let theme = &self.app_context.theme;
        let quick_actions = self.build_quick_actions();
        let (active_summary_line, status_line) = {
            let main_window_state = self.main_window_state.borrow();
            let active_staged_selection_source = main_window_state.active_staged_selection_source();
            (
                main_window_state.active_staged_selection_summary_line(active_staged_selection_source),
                main_window_state.status_line(),
            )
        };

        let (allocated_rectangle, _) = user_interface.allocate_exact_size(vec2(user_interface.available_width(), ACTION_ROW_HEIGHT), Sense::hover());
        user_interface
            .painter()
            .rect_filled(allocated_rectangle, CornerRadius::ZERO, theme.background_primary);

        let mut row_user_interface = user_interface.new_child(
            UiBuilder::new()
                .max_rect(allocated_rectangle)
                .layout(Layout::left_to_right(Align::Center)),
        );
        row_user_interface.add_space(4.0);

        for quick_action in quick_actions {
            let response = draw_toolbar_action_button(
                &self.app_context,
                &mut row_user_interface,
                quick_action.label,
                quick_action.enabled,
                quick_action.is_primary,
            );

            if response.clicked() && quick_action.enabled {
                self.execute_action(quick_action.action);
            }
        }

        row_user_interface.add_space(10.0);
        row_user_interface.label(
            RichText::new(active_summary_line)
                .font(theme.font_library.font_noto_sans.font_small.clone())
                .color(theme.foreground_preview),
        );
        row_user_interface.add_space(12.0);
        row_user_interface.label(
            RichText::new(status_line)
                .font(theme.font_library.font_noto_sans.font_small.clone())
                .color(theme.foreground_preview),
        );
    }
}

impl Widget for AppDesktopMainWindowToolbarView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        user_interface
            .vertical(|user_interface| {
                self.show_menu_row(user_interface);
                self.show_action_row(user_interface);
            })
            .response
    }
}

fn draw_toolbar_header_item(
    app_context: &Arc<AppContext>,
    user_interface: &mut Ui,
    header: &str,
    is_open: bool,
) -> Response {
    let theme = &app_context.theme;
    let font_id = theme.font_library.font_noto_sans.font_header.clone();
    let text_color = theme.foreground;
    let galley = user_interface
        .ctx()
        .fonts(|fonts| fonts.layout_no_wrap(header.to_owned(), font_id.clone(), text_color));
    let desired_size = vec2(galley.size().x + HEADER_HORIZONTAL_PADDING * 2.0, HEADER_ROW_HEIGHT);
    let (allocated_rectangle, response) = user_interface.allocate_exact_size(desired_size, Sense::click());

    let fill = if is_open || response.is_pointer_button_down_on() {
        theme.pressed_tint
    } else if response.hovered() {
        theme.hover_tint
    } else {
        Color32::TRANSPARENT
    };

    user_interface
        .painter()
        .rect_filled(allocated_rectangle, CornerRadius::ZERO, fill);
    user_interface
        .painter()
        .text(allocated_rectangle.center(), Align2::CENTER_CENTER, header, font_id, text_color);

    response
}

fn draw_toolbar_action_button(
    app_context: &Arc<AppContext>,
    user_interface: &mut Ui,
    label: &str,
    enabled: bool,
    is_primary: bool,
) -> Response {
    let theme = &app_context.theme;
    let font_id = theme.font_library.font_noto_sans.font_normal.clone();
    let galley = user_interface
        .ctx()
        .fonts(|fonts| fonts.layout_no_wrap(label.to_owned(), font_id.clone(), theme.foreground));
    let button_size = vec2(galley.size().x + ACTION_BUTTON_HORIZONTAL_PADDING * 2.0, ACTION_ROW_HEIGHT - 8.0);

    let background_color = if is_primary {
        theme.background_control_primary
    } else {
        theme.background_control_secondary
    };
    let disabled_background_color = theme.background_control_secondary_dark;
    let response = user_interface.add_sized(
        button_size,
        Button::new_from_theme(theme)
            .disabled(!enabled)
            .background_color(if enabled { background_color } else { disabled_background_color }),
    );

    user_interface.painter().text(
        response.rect.center(),
        Align2::CENTER_CENTER,
        label,
        font_id,
        if enabled { theme.foreground } else { theme.foreground_preview },
    );

    response
}

fn show_popup_menu(
    app_context: &Arc<AppContext>,
    user_interface: &mut Ui,
    header_rectangle: Rect,
    menu: &ToolbarMenu,
) -> Option<ToolbarAction> {
    let theme = &app_context.theme;
    let font_id = theme.font_library.font_noto_sans.font_normal.clone();
    let popup_width = user_interface.ctx().fonts(|fonts| {
        let widest_label = menu
            .items
            .iter()
            .map(|item| {
                fonts
                    .layout_no_wrap(item.label.to_owned(), font_id.clone(), theme.foreground)
                    .size()
                    .x
            })
            .fold(header_rectangle.width(), f32::max);

        widest_label + 52.0
    });

    let popup_id = Id::new(("app_desktop_toolbar_popup", menu.header));
    let mut selected_action = None;

    Area::new(popup_id)
        .order(Order::Foreground)
        .fixed_pos(pos2(header_rectangle.min.x, header_rectangle.max.y))
        .show(user_interface.ctx(), |popup_user_interface| {
            Frame::new()
                .fill(theme.background_primary)
                .stroke(Stroke::new(1.0, theme.submenu_border))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(0)
                .show(popup_user_interface, |popup_user_interface| {
                    popup_user_interface.set_min_width(popup_width);

                    for (index, item) in menu.items.iter().enumerate() {
                        if item.has_separator_before && index != 0 {
                            draw_menu_separator(popup_user_interface, theme.submenu_border);
                        }

                        let sense = if item.enabled { Sense::click() } else { Sense::hover() };
                        let (item_rectangle, item_response) = popup_user_interface.allocate_exact_size(vec2(popup_width, MENU_ROW_HEIGHT), sense);

                        let fill = if item_response.is_pointer_button_down_on() {
                            theme.pressed_tint
                        } else if item_response.hovered() && item.enabled {
                            theme.hover_tint
                        } else {
                            Color32::TRANSPARENT
                        };
                        popup_user_interface
                            .painter()
                            .rect_filled(item_rectangle, CornerRadius::ZERO, fill);

                        if let Some(is_checked) = item.is_checked {
                            let checkbox_rectangle = Rect::from_min_size(
                                pos2(
                                    item_rectangle.min.x + MENU_CHECKBOX_LEFT_PADDING,
                                    item_rectangle.center().y - MENU_CHECKBOX_SIZE * 0.5,
                                ),
                                vec2(MENU_CHECKBOX_SIZE, MENU_CHECKBOX_SIZE),
                            );
                            popup_user_interface
                                .painter()
                                .rect_filled(checkbox_rectangle, CornerRadius::ZERO, theme.background_control);
                            popup_user_interface.painter().rect_stroke(
                                checkbox_rectangle,
                                CornerRadius::ZERO,
                                Stroke::new(1.0, theme.submenu_border),
                                eframe::egui::StrokeKind::Inside,
                            );

                            if is_checked {
                                IconDraw::draw(popup_user_interface, checkbox_rectangle, &theme.icon_library.icon_handle_common_check_mark);
                            }
                        }

                        let text_color = if item.enabled { theme.foreground } else { theme.foreground_preview };
                        popup_user_interface.painter().text(
                            pos2(
                                item_rectangle.min.x + MENU_CHECKBOX_SIZE + MENU_CHECKBOX_LEFT_PADDING * 2.0 + MENU_TEXT_LEFT_PADDING,
                                item_rectangle.center().y,
                            ),
                            Align2::LEFT_CENTER,
                            item.label,
                            font_id.clone(),
                            text_color,
                        );

                        if item_response.clicked() && item.enabled {
                            selected_action = Some(item.action);
                        }
                    }
                });
        });

    selected_action
}

fn draw_menu_separator(
    user_interface: &mut Ui,
    color: Color32,
) {
    let (separator_rectangle, _) = user_interface.allocate_exact_size(vec2(user_interface.available_width(), 1.0), Sense::hover());
    user_interface
        .painter()
        .rect_filled(separator_rectangle, CornerRadius::ZERO, color);
}
