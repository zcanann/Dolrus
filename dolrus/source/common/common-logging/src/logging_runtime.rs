use std::sync::atomic::{AtomicBool, Ordering};

static LOGGING_INITIALIZED: AtomicBool = AtomicBool::new(false);

pub fn initialize_logging() -> bool {
    !LOGGING_INITIALIZED.swap(true, Ordering::SeqCst)
}
