use crate::{app::App, models::desktop::desktop_app_state::DesktopLaunchOptions};
use anyhow::{Result, anyhow};
use eframe::NativeOptions;
use eframe::egui::{IconData, ViewportBuilder};

static ICON_APP: &[u8] = include_bytes!("../../images/app/app_icon.png");

pub fn run_egui_desktop_shell(
    app_title: &str,
    launch_options: DesktopLaunchOptions,
) -> Result<()> {
    let native_options = create_native_options();

    eframe::run_native(
        app_title,
        native_options,
        Box::new(move |creation_context| Ok(Box::new(App::new(&creation_context.egui_ctx, app_title.to_string(), launch_options.clone())))),
    )
    .map_err(|error| anyhow!(error.to_string()))?;

    Ok(())
}

fn create_native_options() -> NativeOptions {
    let app_icon = image::load_from_memory(ICON_APP)
        .unwrap_or_default()
        .into_rgba8();
    let icon_width = app_icon.width();
    let icon_height = app_icon.height();

    let viewport_builder = ViewportBuilder::default()
        .with_icon(IconData {
            rgba: app_icon.into_raw(),
            width: icon_width,
            height: icon_height,
        })
        .with_inner_size([1280.0, 840.0])
        .with_min_inner_size([512.0, 256.0]);

    #[cfg(not(target_os = "android"))]
    let viewport_builder = viewport_builder.with_decorations(false).with_transparent(true);

    NativeOptions {
        viewport: viewport_builder,
        ..NativeOptions::default()
    }
}
