use eframe::egui::Context;
use std::sync::Arc;

#[derive(Clone)]
pub struct DesktopRepaintSignal {
    request_repaint_callback: Arc<dyn Fn() + Send + Sync>,
}

impl DesktopRepaintSignal {
    pub fn new(request_repaint_callback: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            request_repaint_callback: Arc::new(request_repaint_callback),
        }
    }

    pub fn request_repaint(&self) {
        (self.request_repaint_callback)();
    }

    pub fn from_egui_context(context: Context) -> Self {
        Self::new(move || {
            context.request_repaint();
        })
    }
}

impl Default for DesktopRepaintSignal {
    fn default() -> Self {
        Self::new(|| {})
    }
}
