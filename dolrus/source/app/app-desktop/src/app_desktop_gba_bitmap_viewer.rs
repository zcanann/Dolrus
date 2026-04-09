use std::path::Path;

use common_errors::DolrusError;
use eframe::egui::{self, ColorImage, TextureHandle, Vec2};

use crate::{AppDesktopGbaBitmapCapture, load_gba_bitmap_capture_from_file};

pub fn show_gba_bitmap_capture_in_native_viewer(bitmap_file_path: &Path) -> Result<(), DolrusError> {
    let bitmap_capture = load_gba_bitmap_capture_from_file(bitmap_file_path)?;
    let window_title = build_bitmap_viewer_window_title(&bitmap_capture);
    let initial_viewport_size = build_initial_viewport_size(bitmap_capture.width(), bitmap_capture.height());
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(initial_viewport_size)
            .with_min_inner_size([360.0, 320.0]),
        ..Default::default()
    };

    eframe::run_native(
        &window_title,
        native_options,
        Box::new(move |_creation_context| Ok(Box::new(AppDesktopGbaBitmapViewerApp::new(bitmap_capture)))),
    )
    .map_err(|error| {
        DolrusError::new(format!(
            "app-desktop could not open the native GBA bitmap viewer for '{}': {error}",
            bitmap_file_path.display()
        ))
    })
}

fn build_bitmap_viewer_window_title(bitmap_capture: &AppDesktopGbaBitmapCapture) -> String {
    let file_name = bitmap_capture
        .file_path()
        .file_name()
        .and_then(|file_name| file_name.to_str())
        .unwrap_or("GBA capture");
    format!("Dolrus GBA Viewer - {file_name}")
}

fn build_initial_viewport_size(
    bitmap_width: usize,
    bitmap_height: usize,
) -> [f32; 2] {
    let width_scale = (960.0 / bitmap_width as f32).floor().max(1.0);
    let height_scale = (720.0 / bitmap_height as f32).floor().max(1.0);
    let pixel_scale = width_scale.min(height_scale).min(4.0);
    let scaled_width = (bitmap_width as f32 * pixel_scale).clamp(360.0, 1200.0);
    let scaled_height = (bitmap_height as f32 * pixel_scale + 96.0).clamp(320.0, 900.0);

    [scaled_width, scaled_height]
}

fn fit_bitmap_into_available_space(
    available_size: Vec2,
    bitmap_width: usize,
    bitmap_height: usize,
) -> Vec2 {
    let width_scale = available_size.x / bitmap_width as f32;
    let height_scale = available_size.y / bitmap_height as f32;
    let scale = width_scale.min(height_scale).max(1.0);

    Vec2::new(bitmap_width as f32 * scale, bitmap_height as f32 * scale)
}

struct AppDesktopGbaBitmapViewerApp {
    bitmap_capture: AppDesktopGbaBitmapCapture,
    texture: Option<TextureHandle>,
}

impl AppDesktopGbaBitmapViewerApp {
    fn new(bitmap_capture: AppDesktopGbaBitmapCapture) -> Self {
        Self { bitmap_capture, texture: None }
    }

    fn texture_handle(
        &mut self,
        context: &egui::Context,
    ) -> &TextureHandle {
        self.texture.get_or_insert_with(|| {
            let color_image = ColorImage::from_rgba_unmultiplied([self.bitmap_capture.width(), self.bitmap_capture.height()], self.bitmap_capture.rgba_bytes());
            context.load_texture("gba-bitmap-capture", color_image, egui::TextureOptions::NEAREST)
        })
    }
}

impl eframe::App for AppDesktopGbaBitmapViewerApp {
    fn update(
        &mut self,
        context: &egui::Context,
        _frame: &mut eframe::Frame,
    ) {
        egui::TopBottomPanel::top("viewer-summary").show(context, |ui| {
            ui.heading("Dolrus GBA Viewer");
            ui.label(format!("{} x {} pixels", self.bitmap_capture.width(), self.bitmap_capture.height()));
            ui.monospace(self.bitmap_capture.file_path().display().to_string());
        });

        egui::CentralPanel::default().show(context, |ui| {
            let texture_handle = self.texture_handle(context).clone();
            let available_size = ui.available_size();
            let bitmap_size = fit_bitmap_into_available_space(available_size, self.bitmap_capture.width(), self.bitmap_capture.height());
            let sized_texture = egui::load::SizedTexture::from_handle(&texture_handle);
            let image = egui::Image::from_texture(sized_texture).fit_to_exact_size(bitmap_size);

            ui.centered_and_justified(|ui| {
                ui.add(image);
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::Vec2;

    use super::{build_bitmap_viewer_window_title, build_initial_viewport_size, fit_bitmap_into_available_space};
    use crate::AppDesktopGbaBitmapCapture;

    #[test]
    fn build_bitmap_viewer_window_title_uses_the_capture_file_name() {
        let bitmap_capture = AppDesktopGbaBitmapCapture::new_for_tests(
            "C:/Projects/Dolrus/captures/app-desktop-gba-session.bmp".into(),
            240,
            160,
            vec![0u8; 240 * 160 * 4],
        );

        assert_eq!(
            build_bitmap_viewer_window_title(&bitmap_capture),
            "Dolrus GBA Viewer - app-desktop-gba-session.bmp"
        );
    }

    #[test]
    fn build_initial_viewport_size_scales_small_captures_without_exceeding_the_viewer_cap() {
        assert_eq!(build_initial_viewport_size(240, 160), [960.0, 736.0]);
        assert_eq!(build_initial_viewport_size(480, 320), [960.0, 736.0]);
    }

    #[test]
    fn fit_bitmap_into_available_space_preserves_aspect_ratio() {
        assert_eq!(fit_bitmap_into_available_space(Vec2::new(960.0, 640.0), 480, 320), Vec2::new(960.0, 640.0));
        assert_eq!(fit_bitmap_into_available_space(Vec2::new(1000.0, 500.0), 480, 320), Vec2::new(750.0, 500.0));
    }
}
