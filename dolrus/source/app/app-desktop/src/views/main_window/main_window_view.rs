use crate::app_context::AppContext;
use crate::ui::widgets::docking::dock_root_view::DockRootView;
use crate::ui::widgets::docking::dock_root_view_data::DockRootViewData;
use crate::ui::widgets::docking::docked_window_view::DockedWindowView;
use crate::views::game_library::game_library_view::GameLibraryView;
use crate::views::main_window::main_footer_view::MainFooterView;
use crate::views::main_window::main_title_bar_view::MainTitleBarView;
use crate::views::main_window::main_toolbar_view::MainToolbarView;
use crate::views::main_window::{about_take_over_view::AboutTakeOverView, main_window_take_over_state::MainWindowTakeOverState};
use crate::views::output::output_view::OutputView;
use crate::views::settings::settings_view::SettingsView;
use crate::views::viewport::viewport_view::ViewportView;
use eframe::egui::{Align, Context, Id, Layout, ResizeDirection, Response, Sense, Ui, ViewportCommand, Widget, vec2};
use epaint::CornerRadius;
use epaint::{Rect, pos2};
use std::rc::Rc;
use std::sync::{Arc, RwLock};

#[derive(Clone)]
pub struct MainWindowView {
    app_context: Arc<AppContext>,
    main_title_bar_view: MainTitleBarView,
    main_toolbar_view: MainToolbarView,
    dock_root_view: DockRootView,
    main_footer_view: MainFooterView,
    main_window_take_over_state: Arc<RwLock<MainWindowTakeOverState>>,
    resize_thickness: f32,
}

impl MainWindowView {
    pub fn new(
        app_context: Arc<AppContext>,
        title: Rc<String>,
        corner_radius: CornerRadius,
    ) -> Self {
        let main_window_take_over_state = Arc::new(RwLock::new(MainWindowTakeOverState::None));
        let main_title_bar_view = MainTitleBarView::new(app_context.clone(), corner_radius, 32.0, title);
        let main_toolbar_view = MainToolbarView::new(app_context.clone(), main_window_take_over_state.clone());
        let dock_view_data = Arc::new(DockRootViewData::new());

        let output_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            OutputView::new(app_context.clone()),
            Rc::new("Output".to_string()),
            Rc::new(OutputView::WINDOW_ID.to_string()),
        );
        let settings_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            SettingsView::new(app_context.clone()),
            Rc::new("Settings".to_string()),
            Rc::new(SettingsView::WINDOW_ID.to_string()),
        );
        let viewport_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            ViewportView::new(app_context.clone()),
            Rc::new("Viewport".to_string()),
            Rc::new(ViewportView::WINDOW_ID.to_string()),
        );
        let game_library_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            GameLibraryView::new(app_context.clone()),
            Rc::new("Game Library".to_string()),
            Rc::new(GameLibraryView::WINDOW_ID.to_string()),
        );

        dock_view_data.set_windows(vec![
            Box::new(output_view),
            Box::new(settings_view),
            Box::new(viewport_view),
            Box::new(game_library_view),
        ]);

        Self {
            app_context: app_context.clone(),
            main_title_bar_view,
            main_toolbar_view,
            dock_root_view: DockRootView::new(app_context.clone(), dock_view_data),
            main_footer_view: MainFooterView::new(app_context, corner_radius, 24.0),
            main_window_take_over_state,
            resize_thickness: 4.0,
        }
    }

    fn get_take_over_state(&self) -> MainWindowTakeOverState {
        self.main_window_take_over_state
            .read()
            .map(|main_window_take_over_state| main_window_take_over_state.clone())
            .unwrap_or_default()
    }

    fn clear_take_over_state_shared(main_window_take_over_state: &Arc<RwLock<MainWindowTakeOverState>>) {
        if let Ok(mut take_over_state) = main_window_take_over_state.write() {
            *take_over_state = MainWindowTakeOverState::None;
        }
    }

    fn add_resize_handles(
        context: &Context,
        user_interface: &mut Ui,
        resize_thickness: f32,
    ) {
        let rect = user_interface.max_rect();

        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(rect.min, pos2(rect.min.x + resize_thickness, rect.min.y + resize_thickness)),
            "resize_top_left",
            ResizeDirection::NorthWest,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(pos2(rect.max.x - resize_thickness, rect.min.y), pos2(rect.max.x, rect.min.y + resize_thickness)),
            "resize_top_right",
            ResizeDirection::NorthEast,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(pos2(rect.min.x, rect.max.y - resize_thickness), pos2(rect.min.x + resize_thickness, rect.max.y)),
            "resize_bottom_left",
            ResizeDirection::SouthWest,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(pos2(rect.max.x - resize_thickness, rect.max.y - resize_thickness), rect.max),
            "resize_bottom_right",
            ResizeDirection::SouthEast,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rect.min.x, rect.min.y + resize_thickness),
                pos2(rect.min.x + resize_thickness, rect.max.y - resize_thickness),
            ),
            "resize_left",
            ResizeDirection::West,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rect.max.x - resize_thickness, rect.min.y + resize_thickness),
                pos2(rect.max.x, rect.max.y - resize_thickness),
            ),
            "resize_right",
            ResizeDirection::East,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rect.min.x + resize_thickness, rect.min.y),
                pos2(rect.max.x - resize_thickness, rect.min.y + resize_thickness),
            ),
            "resize_top",
            ResizeDirection::North,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rect.min.x + resize_thickness, rect.max.y - resize_thickness),
                pos2(rect.max.x - resize_thickness, rect.max.y),
            ),
            "resize_bottom",
            ResizeDirection::South,
        );
    }

    fn handle_resize(
        context: &Context,
        user_interface: &mut Ui,
        rect: Rect,
        id: &str,
        resize_direction: ResizeDirection,
    ) {
        use eframe::egui::CursorIcon;

        let response: Response = user_interface.interact(rect, Id::new(id), Sense::click_and_drag());
        let hover_cursor = match resize_direction {
            ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
            ResizeDirection::East | ResizeDirection::West => CursorIcon::ResizeHorizontal,
            ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
            ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
        };
        response.clone().on_hover_cursor(hover_cursor);

        if response.drag_started() {
            context.send_viewport_cmd(ViewportCommand::BeginResize(resize_direction));
        }
    }
}

impl Widget for MainWindowView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        let take_over_state = self.get_take_over_state();
        let app_context = self.app_context.clone();
        let resize_thickness = self.resize_thickness;
        let main_window_take_over_state = self.main_window_take_over_state.clone();
        let main_title_bar_view = self.main_title_bar_view;
        let main_toolbar_view = self.main_toolbar_view;
        let dock_root_view = self.dock_root_view;
        let main_footer_view = self.main_footer_view;

        let response = user_interface
            .allocate_ui_with_layout(user_interface.available_size(), Layout::top_down(Align::Min), |user_interface| {
                user_interface.add(main_title_bar_view);
                user_interface.add(main_toolbar_view);

                if user_interface.available_rect_before_wrap().is_positive() {
                    let content_size = [
                        user_interface.available_width(),
                        user_interface.available_height() - main_footer_view.get_height(),
                    ];

                    match take_over_state {
                        MainWindowTakeOverState::None => {
                            user_interface.add_sized(content_size, dock_root_view);
                        }
                        MainWindowTakeOverState::About => {
                            user_interface.allocate_ui_with_layout(vec2(content_size[0], content_size[1]), Layout::top_down(Align::Min), |user_interface| {
                                let about_take_over_response = AboutTakeOverView::new(app_context.clone()).show(user_interface);

                                if about_take_over_response.should_close {
                                    Self::clear_take_over_state_shared(&main_window_take_over_state);
                                }
                            });
                        }
                    }
                }

                user_interface.add(main_footer_view);
            })
            .response;

        Self::add_resize_handles(&app_context.context, user_interface, resize_thickness);

        response
    }
}
