use crate::GcWiiApploaderBootstrapSurface;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GcWiiApploaderCallbackKind {
    Entry,
    Init,
    Main,
    Close,
}

impl GcWiiApploaderCallbackKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Entry => "entry",
            Self::Init => "init",
            Self::Main => "main",
            Self::Close => "close",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GcWiiApploaderCallbackRegisterUpdate {
    first_argument_register_value: Option<u32>,
    second_argument_register_value: Option<u32>,
    third_argument_register_value: Option<u32>,
}

impl GcWiiApploaderCallbackRegisterUpdate {
    pub const fn new(
        first_argument_register_value: Option<u32>,
        second_argument_register_value: Option<u32>,
        third_argument_register_value: Option<u32>,
    ) -> Self {
        Self {
            first_argument_register_value,
            second_argument_register_value,
            third_argument_register_value,
        }
    }

    pub const fn first_argument_register_value(self) -> Option<u32> {
        self.first_argument_register_value
    }

    pub const fn second_argument_register_value(self) -> Option<u32> {
        self.second_argument_register_value
    }

    pub const fn third_argument_register_value(self) -> Option<u32> {
        self.third_argument_register_value
    }
}

pub fn gc_wii_apploader_callback_register_update<Surface>(
    apploader_bootstrap_surface: &Surface,
    callback_kind: GcWiiApploaderCallbackKind,
) -> GcWiiApploaderCallbackRegisterUpdate
where
    Surface: GcWiiApploaderBootstrapSurface,
{
    match callback_kind {
        GcWiiApploaderCallbackKind::Entry => GcWiiApploaderCallbackRegisterUpdate::new(
            Some(apploader_bootstrap_surface.init_function_pointer_address()),
            Some(apploader_bootstrap_surface.main_function_pointer_address()),
            Some(apploader_bootstrap_surface.close_function_pointer_address()),
        ),
        GcWiiApploaderCallbackKind::Init => GcWiiApploaderCallbackRegisterUpdate::new(Some(apploader_bootstrap_surface.report_stub_address()), None, None),
        GcWiiApploaderCallbackKind::Main => GcWiiApploaderCallbackRegisterUpdate::new(
            Some(apploader_bootstrap_surface.transfer_target_pointer_address()),
            Some(apploader_bootstrap_surface.transfer_length_pointer_address()),
            Some(apploader_bootstrap_surface.transfer_disc_offset_pointer_address()),
        ),
        GcWiiApploaderCallbackKind::Close => GcWiiApploaderCallbackRegisterUpdate::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::{GcWiiApploaderCallbackKind, GcWiiApploaderCallbackRegisterUpdate, gc_wii_apploader_callback_register_update};
    use crate::GcWiiApploaderBootstrapSurface;

    #[derive(Clone, Copy)]
    struct TestApploaderBootstrapSurface;

    impl GcWiiApploaderBootstrapSurface for TestApploaderBootstrapSurface {
        fn init_function_pointer_address(&self) -> u32 {
            0x8000_3100
        }

        fn main_function_pointer_address(&self) -> u32 {
            0x8000_3104
        }

        fn close_function_pointer_address(&self) -> u32 {
            0x8000_3108
        }

        fn report_stub_address(&self) -> u32 {
            0x8130_0000
        }

        fn report_stub_word_value(&self) -> u32 {
            0x4E80_0020
        }

        fn transfer_target_pointer_address(&self) -> u32 {
            0x8130_0004
        }

        fn transfer_length_pointer_address(&self) -> u32 {
            0x8130_0008
        }

        fn transfer_disc_offset_pointer_address(&self) -> u32 {
            0x8130_000C
        }
    }

    #[test]
    fn reports_each_callback_kind_label() {
        assert_eq!(GcWiiApploaderCallbackKind::Entry.as_str(), "entry");
        assert_eq!(GcWiiApploaderCallbackKind::Init.as_str(), "init");
        assert_eq!(GcWiiApploaderCallbackKind::Main.as_str(), "main");
        assert_eq!(GcWiiApploaderCallbackKind::Close.as_str(), "close");
    }

    #[test]
    fn builds_entry_callback_register_updates() {
        let register_update = gc_wii_apploader_callback_register_update(&TestApploaderBootstrapSurface, GcWiiApploaderCallbackKind::Entry);

        assert_eq!(
            register_update,
            GcWiiApploaderCallbackRegisterUpdate::new(Some(0x8000_3100), Some(0x8000_3104), Some(0x8000_3108))
        );
    }

    #[test]
    fn builds_init_callback_register_updates() {
        let register_update = gc_wii_apploader_callback_register_update(&TestApploaderBootstrapSurface, GcWiiApploaderCallbackKind::Init);

        assert_eq!(register_update, GcWiiApploaderCallbackRegisterUpdate::new(Some(0x8130_0000), None, None));
    }

    #[test]
    fn builds_main_callback_register_updates() {
        let register_update = gc_wii_apploader_callback_register_update(&TestApploaderBootstrapSurface, GcWiiApploaderCallbackKind::Main);

        assert_eq!(
            register_update,
            GcWiiApploaderCallbackRegisterUpdate::new(Some(0x8130_0004), Some(0x8130_0008), Some(0x8130_000C))
        );
    }

    #[test]
    fn leaves_close_callback_registers_unchanged() {
        let register_update = gc_wii_apploader_callback_register_update(&TestApploaderBootstrapSurface, GcWiiApploaderCallbackKind::Close);

        assert_eq!(register_update, GcWiiApploaderCallbackRegisterUpdate::default());
    }
}
