use crate::app_context::AppContext;
use crate::views::viewport::viewport_frame_presentation::{
    GBA_VIEWPORT_TEXTURE_HEIGHT, GBA_VIEWPORT_TEXTURE_WIDTH, new_client_display_buffer, sync_client_display_buffer_from_visible_frames,
};
use eframe::egui::{Align2, Color32, Key, Rect, Response, Sense, TextureOptions, Ui, Widget, pos2, vec2};
use emulation_gba_input::GbaKey;
use epaint::{ColorImage, CornerRadius, TextureHandle};
use runtime_gba_session::RuntimeGbaLinkedSessionPublishedFrame;
use std::sync::{Arc, RwLock};

struct ViewportPresentationState {
    uploaded_frame_serial: Option<u64>,
    texture: Option<TextureHandle>,
    display_buffer: Arc<ColorImage>,
}

impl Default for ViewportPresentationState {
    fn default() -> Self {
        Self {
            uploaded_frame_serial: None,
            texture: None,
            display_buffer: Arc::new(new_client_display_buffer()),
        }
    }
}

#[derive(Clone)]
pub struct ViewportView {
    app_context: Arc<AppContext>,
    presentation_state: Arc<RwLock<ViewportPresentationState>>,
}

impl ViewportView {
    pub const WINDOW_ID: &'static str = "window_viewport";

    pub fn new(app_context: Arc<AppContext>) -> Self {
        Self {
            app_context,
            presentation_state: Arc::new(RwLock::new(ViewportPresentationState::default())),
        }
    }

    fn sync_texture_from_session_frame(&self) -> Option<TextureHandle> {
        let published_frames = {
            let desktop_app_state = self.app_context.desktop_app_state.read().ok()?;
            desktop_app_state.with_gba_frame_states(|frame_serial, published_frames| {
                let mut cloned_published_frames = smallvec::SmallVec::<[Arc<RuntimeGbaLinkedSessionPublishedFrame>; 4]>::new();
                cloned_published_frames.extend(published_frames.iter().cloned());
                (frame_serial, cloned_published_frames)
            })
        };
        let mut presentation_state = self.presentation_state.write().ok()?;
        let Some((frame_serial, published_frames)) = published_frames else {
            return presentation_state.texture.clone();
        };
        if presentation_state.uploaded_frame_serial != Some(frame_serial) {
            sync_client_display_buffer_from_visible_frames(Arc::make_mut(&mut presentation_state.display_buffer), published_frames.as_slice());
            let display_buffer = Arc::clone(&presentation_state.display_buffer);

            if let Some(texture) = presentation_state.texture.as_mut() {
                texture.set(display_buffer, TextureOptions::NEAREST);
            } else {
                presentation_state.texture = Some(
                    self.app_context
                        .context
                        .load_texture("dolrus_gba_viewport", display_buffer, TextureOptions::NEAREST),
                );
            }

            presentation_state.uploaded_frame_serial = Some(frame_serial);
        }

        presentation_state.texture.clone()
    }

    fn resolve_viewport_image_rect(viewport_rect: Rect) -> Rect {
        let scale = (viewport_rect.width() / GBA_VIEWPORT_TEXTURE_WIDTH as f32).min(viewport_rect.height() / GBA_VIEWPORT_TEXTURE_HEIGHT as f32);
        let image_size = vec2(
            (GBA_VIEWPORT_TEXTURE_WIDTH as f32 * scale).max(1.0),
            (GBA_VIEWPORT_TEXTURE_HEIGHT as f32 * scale).max(1.0),
        );

        Rect::from_center_size(viewport_rect.center(), image_size)
    }

    fn pressed_keys_mask(
        user_interface: &Ui,
        viewport_has_focus: bool,
    ) -> u16 {
        if !viewport_has_focus {
            return 0;
        }

        let mut pressed_keys_mask = 0;
        user_interface.input(|input_state| {
            if input_state.key_down(Key::Z) {
                pressed_keys_mask |= GbaKey::A.bit_mask();
            }
            if input_state.key_down(Key::X) {
                pressed_keys_mask |= GbaKey::B.bit_mask();
            }
            if input_state.key_down(Key::Backspace) {
                pressed_keys_mask |= GbaKey::Select.bit_mask();
            }
            if input_state.key_down(Key::Enter) {
                pressed_keys_mask |= GbaKey::Start.bit_mask();
            }
            if input_state.key_down(Key::ArrowRight) {
                pressed_keys_mask |= GbaKey::Right.bit_mask();
            }
            if input_state.key_down(Key::ArrowLeft) {
                pressed_keys_mask |= GbaKey::Left.bit_mask();
            }
            if input_state.key_down(Key::ArrowUp) {
                pressed_keys_mask |= GbaKey::Up.bit_mask();
            }
            if input_state.key_down(Key::ArrowDown) {
                pressed_keys_mask |= GbaKey::Down.bit_mask();
            }
            if input_state.key_down(Key::A) {
                pressed_keys_mask |= GbaKey::L.bit_mask();
            }
            if input_state.key_down(Key::S) {
                pressed_keys_mask |= GbaKey::R.bit_mask();
            }
        });

        pressed_keys_mask
    }
}

impl Widget for ViewportView {
    fn ui(
        self,
        user_interface: &mut Ui,
    ) -> Response {
        let theme = &self.app_context.theme;
        let texture = self.sync_texture_from_session_frame();
        let viewport_rect = user_interface.available_rect_before_wrap();
        let response = user_interface.allocate_rect(viewport_rect, Sense::click());

        if !viewport_rect.is_positive() {
            return response;
        }

        if response.clicked() {
            response.request_focus();
        }

        let pressed_keys_mask = Self::pressed_keys_mask(user_interface, response.has_focus());
        if let Ok(mut desktop_app_state) = self.app_context.desktop_app_state.write() {
            desktop_app_state.set_gba_pressed_keys_mask(pressed_keys_mask);
        }

        user_interface
            .painter()
            .rect_filled(viewport_rect, CornerRadius::ZERO, Color32::BLACK);

        if let Some(texture) = texture {
            let image_rect = Self::resolve_viewport_image_rect(viewport_rect);
            user_interface
                .painter()
                .image(texture.id(), image_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        } else if let Ok(desktop_app_state) = self.app_context.desktop_app_state.read() {
            let (headline, subline) = match desktop_app_state.launched_entry() {
                Some(launched_entry) => (launched_entry.name.as_str(), "Launching live viewport..."),
                None => ("Viewport", "Double-click a game to launch it."),
            };

            user_interface.painter().text(
                viewport_rect.center_top() + vec2(0.0, viewport_rect.height() * 0.36),
                Align2::CENTER_TOP,
                headline,
                theme.font_library.font_noto_sans.font_window_title.clone(),
                theme.foreground,
            );
            user_interface.painter().text(
                viewport_rect.center_top() + vec2(0.0, viewport_rect.height() * 0.36 + 28.0),
                Align2::CENTER_TOP,
                subline,
                theme.font_library.font_noto_sans.font_normal.clone(),
                theme.foreground,
            );
        } else {
            user_interface.painter().text(
                viewport_rect.center(),
                Align2::CENTER_CENTER,
                "Viewport unavailable.",
                theme.font_library.font_noto_sans.font_normal.clone(),
                theme.foreground,
            );
        }

        response
    }
}
