use crate::app_context::AppContext;
use crate::ui::widgets::docking::dock_root_view::DockRootView;
use crate::ui::widgets::docking::dock_root_view_data::DockRootViewData;
use crate::ui::widgets::docking::docked_window_view::DockedWindowView;
use crate::views::main_window::main_footer_view::MainFooterView;
use crate::views::main_window::main_title_bar_view::MainTitleBarView;
use crate::views::main_window::main_toolbar_view::MainToolbarView;
#[cfg(feature = "gc-wii")]
use app_desktop_deprecated::AppDesktopGcWiiDiagnosticsView;
use app_desktop_deprecated::{
    AppDesktopCaptureView, AppDesktopGameLibraryView, AppDesktopLaunchOutputView, AppDesktopLaunchPlanView, AppDesktopMainWindowState,
    AppDesktopStagedSessionsView,
};
use eframe::egui::{Align, Context, Id, Layout, ResizeDirection, Response, Sense, Ui, ViewportCommand, Widget};
use epaint::CornerRadius;
use epaint::{Rect, pos2};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone)]
pub struct MainWindowView {
    app_context: Arc<AppContext>,
    main_title_bar_view: MainTitleBarView,
    main_toolbar_view: MainToolbarView,
    dock_root_view: DockRootView,
    main_footer_view: MainFooterView,
    resize_thickness: f32,
}

impl MainWindowView {
    pub fn new(
        app_context: Arc<AppContext>,
        main_window_state: Rc<RefCell<AppDesktopMainWindowState>>,
        title: Rc<String>,
        corner_radius: CornerRadius,
    ) -> Self {
        let main_title_bar_view = MainTitleBarView::new(app_context.clone(), corner_radius, 32.0, title);
        let main_toolbar_view = MainToolbarView::new(app_context.clone(), main_window_state.clone());
        let dock_view_data = Arc::new(DockRootViewData::new());

        let game_library_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            AppDesktopGameLibraryView::new(main_window_state.clone()),
            Rc::new("Game Library".to_string()),
            Rc::new(AppDesktopGameLibraryView::WINDOW_ID.to_string()),
        );

        let staging_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            AppDesktopStagedSessionsView::new(main_window_state.clone()),
            Rc::new("Current Game".to_string()),
            Rc::new(AppDesktopStagedSessionsView::WINDOW_ID.to_string()),
        );

        let capture_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            AppDesktopCaptureView::new(main_window_state.clone()),
            Rc::new("Screen".to_string()),
            Rc::new(AppDesktopCaptureView::WINDOW_ID.to_string()),
        );

        let launch_plan_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            AppDesktopLaunchPlanView::new(main_window_state.clone()),
            Rc::new("Launch".to_string()),
            Rc::new(AppDesktopLaunchPlanView::WINDOW_ID.to_string()),
        );

        let output_view = DockedWindowView::new(
            app_context.clone(),
            dock_view_data.clone(),
            AppDesktopLaunchOutputView::new(main_window_state.clone()),
            Rc::new("Output".to_string()),
            Rc::new(AppDesktopLaunchOutputView::WINDOW_ID.to_string()),
        );

        let docked_windows: Vec<Box<dyn crate::ui::widgets::docking::dockable_window::DockableWindow>> = vec![
            Box::new(game_library_view),
            Box::new(staging_view),
            Box::new(capture_view),
            Box::new(launch_plan_view),
            Box::new(output_view),
        ];

        #[cfg(feature = "gc-wii")]
        let docked_windows = {
            let mut docked_windows = docked_windows;
            docked_windows.push(Box::new(DockedWindowView::new(
                app_context.clone(),
                dock_view_data.clone(),
                AppDesktopGcWiiDiagnosticsView::new(main_window_state.clone()),
                Rc::new("GC/Wii Diagnostics".to_string()),
                Rc::new(AppDesktopGcWiiDiagnosticsView::WINDOW_ID.to_string()),
            )));
            docked_windows
        };

        dock_view_data.set_windows(docked_windows);

        let dock_root_view = DockRootView::new(app_context.clone(), dock_view_data);
        let main_footer_view = MainFooterView::new(app_context.clone(), corner_radius, 24.0);

        Self {
            app_context,
            main_title_bar_view,
            main_toolbar_view,
            dock_root_view,
            main_footer_view,
            resize_thickness: 4.0,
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
        let drag_started = response.drag_started();

        match resize_direction {
            ResizeDirection::North | ResizeDirection::South => {
                response.on_hover_cursor(CursorIcon::ResizeVertical);
            }
            ResizeDirection::East | ResizeDirection::West => {
                response.on_hover_cursor(CursorIcon::ResizeHorizontal);
            }
            ResizeDirection::NorthEast | ResizeDirection::SouthWest => {
                response.on_hover_cursor(CursorIcon::ResizeNeSw);
            }
            ResizeDirection::NorthWest | ResizeDirection::SouthEast => {
                response.on_hover_cursor(CursorIcon::ResizeNwSe);
            }
        }

        if drag_started {
            context.send_viewport_cmd(ViewportCommand::BeginResize(resize_direction));
        }
    }
}

impl Widget for MainWindowView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        let response = user_interface
            .allocate_ui_with_layout(user_interface.available_size(), Layout::top_down(Align::Min), |user_interface| {
                user_interface.add(self.main_title_bar_view);
                user_interface.add(self.main_toolbar_view);

                if user_interface.available_rect_before_wrap().is_positive() {
                    user_interface.add_sized(
                        [
                            user_interface.available_width(),
                            user_interface.available_height() - self.main_footer_view.get_height(),
                        ],
                        self.dock_root_view,
                    );
                }

                user_interface.add(self.main_footer_view);
            })
            .response;

        Self::add_resize_handles(&self.app_context.context, user_interface, self.resize_thickness);

        response
    }
}
