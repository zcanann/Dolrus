use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use common_errors::DolrusError;
use eframe::NativeOptions;
use eframe::egui::{self, IconData, ViewportBuilder, Visuals};
use epaint::{CornerRadius, Rgba, vec2};

use crate::AppDesktopGbaBrowseCatalog;
use crate::app_desktop_main_window_state::AppDesktopMainWindowState;
use crate::ui::theme::AppDesktopTheme;
use crate::views::main_window::app_desktop_main_window_view::AppDesktopMainWindowView;

const APP_NAME: &str = "Dolrus Desktop";
static ICON_APP: &[u8] = include_bytes!("../../../../../../../squalr_workspace/squalr/images/app/app_icon.png");

#[derive(Clone)]
pub struct App {
    main_window_state: Rc<RefCell<AppDesktopMainWindowState>>,
    main_window_view: AppDesktopMainWindowView,
    corner_radius: CornerRadius,
    theme: Arc<AppDesktopTheme>,
}

impl App {
    pub fn new(
        context: &egui::Context,
        working_directory: PathBuf,
        browse_catalog: AppDesktopGbaBrowseCatalog,
    ) -> Self {
        let theme = Arc::new(AppDesktopTheme::new(context));
        apply_app_desktop_theme(context, &theme);

        let main_window_state = Rc::new(RefCell::new(AppDesktopMainWindowState::new(working_directory, browse_catalog)));
        let main_window_view = AppDesktopMainWindowView::new(context, main_window_state.clone(), theme.clone());

        Self {
            main_window_state,
            main_window_view,
            corner_radius: CornerRadius::same(8),
            theme,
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

    fn update(
        &mut self,
        context: &egui::Context,
        _frame: &mut eframe::Frame,
    ) {
        self.main_window_state
            .borrow_mut()
            .poll_pending_launch_result(context);

        let app_frame = egui::Frame::new()
            .fill(self.theme.background_primary)
            .corner_radius(self.corner_radius)
            .stroke(egui::Stroke::NONE)
            .outer_margin(2.0);

        egui::CentralPanel::default()
            .frame(app_frame)
            .show(context, |user_interface| {
                user_interface.style_mut().spacing.item_spacing = vec2(0.0, 0.0);
                user_interface.add(self.main_window_view.clone());
            });
    }
}

pub fn create_native_options() -> NativeOptions {
    NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(build_app_icon_data())
            .with_inner_size([1280.0, 900.0])
            .with_min_inner_size([960.0, 720.0])
            .with_decorations(false)
            .with_transparent(true),
        ..NativeOptions::default()
    }
}

pub fn show_app_desktop_main_window_in_native_window(working_directory: &std::path::Path) -> Result<(), DolrusError> {
    let browse_catalog = crate::load_gba_game_library_browse_catalog(working_directory)?;
    let working_directory_for_app = working_directory.to_path_buf();
    let working_directory_for_error = working_directory_for_app.clone();

    eframe::run_native(
        APP_NAME,
        create_native_options(),
        Box::new(move |creation_context| {
            Ok(Box::new(App::new(
                &creation_context.egui_ctx,
                working_directory_for_app.clone(),
                browse_catalog.clone(),
            )))
        }),
    )
    .map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not open the native main window from '{}': {error}",
            working_directory_for_error.display()
        ))
    })
}

fn apply_app_desktop_theme(
    context: &egui::Context,
    theme: &AppDesktopTheme,
) {
    let mut style = (*context.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.override_text_color = Some(theme.foreground);
    style.visuals.panel_fill = theme.background_primary;
    style.visuals.window_fill = theme.background_primary;
    style.visuals.window_stroke = egui::Stroke::NONE;
    style.visuals.faint_bg_color = theme.background_panel;
    style.visuals.extreme_bg_color = theme.background_panel;
    style.visuals.selection.bg_fill = theme.selected_background;
    style.visuals.selection.stroke = egui::Stroke::new(1.0, theme.selected_border);
    style.visuals.widgets.noninteractive.bg_fill = theme.background_panel;
    style.visuals.widgets.noninteractive.weak_bg_fill = theme.background_panel;
    style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, theme.submenu_border);
    style.visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);
    style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, theme.foreground);
    style.visuals.widgets.inactive.bg_fill = theme.background_control;
    style.visuals.widgets.inactive.weak_bg_fill = theme.background_control_secondary_dark;
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, theme.submenu_border);
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
    style.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, theme.foreground);
    style.visuals.widgets.hovered.bg_fill = theme.background_control_secondary;
    style.visuals.widgets.hovered.weak_bg_fill = theme.background_control_primary_light;
    style.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, theme.background_control_primary_light);
    style.visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
    style.visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, theme.foreground);
    style.visuals.widgets.active.bg_fill = theme.background_control_primary_dark;
    style.visuals.widgets.active.weak_bg_fill = theme.background_control_primary;
    style.visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, theme.selected_border);
    style.visuals.widgets.active.corner_radius = CornerRadius::same(6);
    style.visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, theme.foreground);
    style.visuals.widgets.open.bg_fill = theme.background_control_primary_dark;
    style.visuals.widgets.open.weak_bg_fill = theme.background_control_primary;
    style.visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, theme.selected_border);
    style.visuals.widgets.open.corner_radius = CornerRadius::same(6);
    style.visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0, theme.foreground);
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.button_padding = vec2(12.0, 7.0);
    context.set_style(style);
}

fn build_app_icon_data() -> IconData {
    let app_icon = image::load_from_memory(ICON_APP)
        .unwrap_or_default()
        .into_rgba8();

    IconData {
        rgba: app_icon.clone().into_raw(),
        width: app_icon.width(),
        height: app_icon.height(),
    }
}
