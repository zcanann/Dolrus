use eframe::egui::{Context, TextureOptions};
use epaint::{ColorImage, TextureHandle};

static ICON_LOGO: &[u8] = include_bytes!("../../../../../../../../squalr_workspace/squalr/images/app/app_icon_small.png");
static ICON_CLOSE: &[u8] = include_bytes!("../../../../../../../../squalr_workspace/squalr/images/app/close.png");
static ICON_MINIMIZE: &[u8] = include_bytes!("../../../../../../../../squalr_workspace/squalr/images/app/minimize.png");
static ICON_MAXIMIZE: &[u8] = include_bytes!("../../../../../../../../squalr_workspace/squalr/images/app/maximize.png");
static ICON_CHECK_MARK: &[u8] = include_bytes!("../../../../../../../../squalr_workspace/squalr/images/app/common/check_mark.png");

#[derive(Clone)]
pub struct AppDesktopIconLibrary {
    pub icon_handle_logo: TextureHandle,
    pub icon_handle_close: TextureHandle,
    pub icon_handle_minimize: TextureHandle,
    pub icon_handle_maximize: TextureHandle,
    pub icon_handle_common_check_mark: TextureHandle,
}

impl AppDesktopIconLibrary {
    pub fn new(context: &Context) -> Self {
        Self {
            icon_handle_logo: Self::load_icon(context, "app-desktop-logo", ICON_LOGO),
            icon_handle_close: Self::load_icon(context, "app-desktop-close", ICON_CLOSE),
            icon_handle_minimize: Self::load_icon(context, "app-desktop-minimize", ICON_MINIMIZE),
            icon_handle_maximize: Self::load_icon(context, "app-desktop-maximize", ICON_MAXIMIZE),
            icon_handle_common_check_mark: Self::load_icon(context, "app-desktop-check", ICON_CHECK_MARK),
        }
    }

    fn load_icon(
        context: &Context,
        identifier: &str,
        bytes: &[u8],
    ) -> TextureHandle {
        let icon = image::load_from_memory(bytes).unwrap_or_default().into_rgba8();
        let size = [icon.width() as usize, icon.height() as usize];
        let pixels = icon.into_raw();

        context.load_texture(identifier, ColorImage::from_rgba_unmultiplied(size, &pixels), TextureOptions::LINEAR)
    }
}
