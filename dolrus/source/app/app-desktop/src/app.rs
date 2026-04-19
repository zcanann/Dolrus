use crate::models::docking::docking_manager::DockingManager;
use crate::models::docking::settings::dockable_window_settings::DockableWindowSettings;
use crate::models::desktop::desktop_app_state::DesktopLaunchOptions;
use crate::views::main_window::main_window_view::MainWindowView;
use crate::{app_context::AppContext, ui::theme::Theme};
use eframe::egui::{CentralPanel, Context, Frame, Visuals};
use epaint::{CornerRadius, Rgba, vec2};
use std::sync::RwLock;
use std::time::Duration;
use std::{rc::Rc, sync::Arc};

#[derive(Clone)]
pub struct App {
    app_context: Arc<AppContext>,
    main_window_view: MainWindowView,
    corner_radius: CornerRadius,
}

impl App {
    pub fn new(
        context: &Context,
        app_title: String,
        launch_options: DesktopLaunchOptions,
    ) -> Self {
        let theme = Arc::new(Theme::new(context));
        // Create built in docked windows.
        let main_dock_root = DockableWindowSettings::get_dock_layout_settings();
        let docking_manager = Arc::new(RwLock::new(DockingManager::new(main_dock_root)));
        let app_context = Arc::new(AppContext::new(context.clone(), theme, docking_manager, launch_options));
        let corner_radius = CornerRadius::same(8);
        let main_window_view = MainWindowView::new(app_context.clone(), Rc::new(app_title), corner_radius);

        Self {
            app_context,
            main_window_view,
            corner_radius,
        }
    }
}

impl eframe::App for App {
    fn clear_color(
        &self,
        _visuals: &Visuals,
    ) -> [f32; 4] {
        Rgba::TRANSPARENT.to_array()
    }

    fn on_exit(
        &mut self,
        _gl: Option<&eframe::glow::Context>,
    ) {
        if let Ok(mut desktop_app_state) = self.app_context.desktop_app_state.write() {
            desktop_app_state.save_settings();
        }
    }

    fn update(
        &mut self,
        context: &Context,
        _frame: &mut eframe::Frame,
    ) {
        let session_is_active = if let Ok(mut desktop_app_state) = self.app_context.desktop_app_state.write() {
            desktop_app_state.advance_gba_session();
            desktop_app_state.has_active_gba_session()
        } else {
            false
        };
        if session_is_active {
            context.request_repaint_after(Duration::from_millis(16));
        }

        let app_frame = Frame::new()
            .corner_radius(self.corner_radius)
            .stroke(context.style().visuals.widgets.noninteractive.fg_stroke)
            .outer_margin(2.0);

        CentralPanel::default()
            .frame(app_frame)
            .show(context, move |user_interface| {
                user_interface.style_mut().spacing.item_spacing = vec2(0.0, 0.0);
                user_interface.add(self.main_window_view.clone());
            });
    }
}
