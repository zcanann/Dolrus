use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, RwLock};

use eframe::egui::{Align, Context, Id, Layout, Rect, ResizeDirection, Response, Sense, Ui, Widget, pos2};
use epaint::CornerRadius;

use crate::app_context::AppContext;
use crate::app_desktop_main_window_state::AppDesktopMainWindowState;
use crate::models::docking::docking_manager::DockingManager;
use crate::models::docking::settings::dockable_window_settings::DockableWindowSettings;
use crate::ui::theme::AppDesktopTheme;
use crate::ui::widgets::docking::dock_root_view::DockRootView;
use crate::ui::widgets::docking::dock_root_view_data::DockRootViewData;
use crate::ui::widgets::docking::docked_window_view::DockedWindowView;
use crate::views::main_window::app_desktop_capture_view::AppDesktopCaptureView;
use crate::views::main_window::app_desktop_game_library_view::AppDesktopGameLibraryView;
use crate::views::main_window::app_desktop_launch_output_view::AppDesktopLaunchOutputView;
use crate::views::main_window::app_desktop_launch_plan_view::AppDesktopLaunchPlanView;
use crate::views::main_window::app_desktop_main_window_footer_view::AppDesktopMainWindowFooterView;
use crate::views::main_window::app_desktop_main_window_title_bar_view::AppDesktopMainWindowTitleBarView;
use crate::views::main_window::app_desktop_main_window_toolbar_view::AppDesktopMainWindowToolbarView;
use crate::views::main_window::app_desktop_staged_sessions_view::AppDesktopStagedSessionsView;

#[derive(Clone)]
pub struct AppDesktopMainWindowView {
    app_context: Arc<AppContext>,
    main_window_title_bar_view: AppDesktopMainWindowTitleBarView,
    main_window_toolbar_view: AppDesktopMainWindowToolbarView,
    dock_root_view: DockRootView,
    main_window_footer_view: AppDesktopMainWindowFooterView,
    resize_thickness: f32,
}

impl AppDesktopMainWindowView {
    pub fn new(
        context: &Context,
        main_window_state: Rc<RefCell<AppDesktopMainWindowState>>,
        theme: Arc<AppDesktopTheme>,
    ) -> Self {
        let footer_state = main_window_state.clone();
        let docking_manager = Arc::new(RwLock::new(DockingManager::new(DockableWindowSettings::get_dock_layout_settings())));
        let app_context = Arc::new(AppContext::new(context.clone(), theme.clone(), docking_manager));
        let corner_radius = CornerRadius::same(8);
        let main_window_title_bar_view = AppDesktopMainWindowTitleBarView::new(app_context.clone(), corner_radius, 32.0, Rc::new("Dolrus".to_owned()));
        let main_window_toolbar_view = AppDesktopMainWindowToolbarView::new(app_context.clone(), main_window_state.clone());
        let dock_view_data = Arc::new(DockRootViewData::new());

        let game_library_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            AppDesktopGameLibraryView::new(main_window_state.clone()),
            Rc::new("Game Library".to_owned()),
            Rc::new(AppDesktopGameLibraryView::WINDOW_ID.to_owned()),
        );
        let staged_sessions_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            AppDesktopStagedSessionsView::new(main_window_state.clone()),
            Rc::new("Staging".to_owned()),
            Rc::new(AppDesktopStagedSessionsView::WINDOW_ID.to_owned()),
        );
        let capture_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            AppDesktopCaptureView::new(main_window_state.clone()),
            Rc::new("Capture Viewer".to_owned()),
            Rc::new(AppDesktopCaptureView::WINDOW_ID.to_owned()),
        );
        let launch_plan_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            AppDesktopLaunchPlanView::new(main_window_state.clone()),
            Rc::new("Launch Plan".to_owned()),
            Rc::new(AppDesktopLaunchPlanView::WINDOW_ID.to_owned()),
        );
        let launch_output_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            AppDesktopLaunchOutputView::new(main_window_state),
            Rc::new("Launch Output".to_owned()),
            Rc::new(AppDesktopLaunchOutputView::WINDOW_ID.to_owned()),
        );

        dock_view_data.set_windows(vec![
            Box::new(game_library_view),
            Box::new(staged_sessions_view),
            Box::new(capture_view),
            Box::new(launch_plan_view),
            Box::new(launch_output_view),
        ]);

        let dock_root_view = DockRootView::new(app_context.clone(), dock_view_data);
        let main_window_footer_view = AppDesktopMainWindowFooterView::new((*theme).clone(), footer_state, corner_radius, 24.0);

        Self {
            app_context,
            main_window_title_bar_view,
            main_window_toolbar_view,
            dock_root_view,
            main_window_footer_view,
            resize_thickness: 4.0,
        }
    }

    fn add_resize_handles(
        context: &Context,
        user_interface: &mut Ui,
        resize_thickness: f32,
    ) {
        let rectangle = user_interface.max_rect();

        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(rectangle.min, pos2(rectangle.min.x + resize_thickness, rectangle.min.y + resize_thickness)),
            "resize_top_left",
            ResizeDirection::NorthWest,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rectangle.max.x - resize_thickness, rectangle.min.y),
                pos2(rectangle.max.x, rectangle.min.y + resize_thickness),
            ),
            "resize_top_right",
            ResizeDirection::NorthEast,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rectangle.min.x, rectangle.max.y - resize_thickness),
                pos2(rectangle.min.x + resize_thickness, rectangle.max.y),
            ),
            "resize_bottom_left",
            ResizeDirection::SouthWest,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(pos2(rectangle.max.x - resize_thickness, rectangle.max.y - resize_thickness), rectangle.max),
            "resize_bottom_right",
            ResizeDirection::SouthEast,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rectangle.min.x, rectangle.min.y + resize_thickness),
                pos2(rectangle.min.x + resize_thickness, rectangle.max.y - resize_thickness),
            ),
            "resize_left",
            ResizeDirection::West,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rectangle.max.x - resize_thickness, rectangle.min.y + resize_thickness),
                pos2(rectangle.max.x, rectangle.max.y - resize_thickness),
            ),
            "resize_right",
            ResizeDirection::East,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rectangle.min.x + resize_thickness, rectangle.min.y),
                pos2(rectangle.max.x - resize_thickness, rectangle.min.y + resize_thickness),
            ),
            "resize_top",
            ResizeDirection::North,
        );
        Self::handle_resize(
            context,
            user_interface,
            Rect::from_min_max(
                pos2(rectangle.min.x + resize_thickness, rectangle.max.y - resize_thickness),
                pos2(rectangle.max.x - resize_thickness, rectangle.max.y),
            ),
            "resize_bottom",
            ResizeDirection::South,
        );
    }

    fn handle_resize(
        context: &Context,
        user_interface: &mut Ui,
        rectangle: Rect,
        id: &str,
        resize_direction: ResizeDirection,
    ) {
        let response = user_interface.interact(rectangle, Id::new(id), Sense::click_and_drag());
        if response.drag_started() {
            context.send_viewport_cmd(eframe::egui::ViewportCommand::BeginResize(resize_direction));
        }
    }
}

impl Widget for AppDesktopMainWindowView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        let footer_height = self.main_window_footer_view.get_height();
        let response = user_interface
            .allocate_ui_with_layout(user_interface.available_size(), Layout::top_down(Align::Min), |user_interface| {
                user_interface.add(self.main_window_title_bar_view);
                user_interface.add(self.main_window_toolbar_view);
                if user_interface.available_rect_before_wrap().is_positive() {
                    user_interface.add_sized(
                        [
                            user_interface.available_width(),
                            user_interface.available_height() - footer_height,
                        ],
                        self.dock_root_view,
                    );
                }
                user_interface.add(self.main_window_footer_view);
            })
            .response;

        Self::add_resize_handles(&self.app_context.context, user_interface, self.resize_thickness);
        response
    }
}
