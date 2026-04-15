use crate::{GcWiiApploaderBootstrapSurface, GcWiiApploaderCallbackKind, GcWiiApploaderCallbackRegisterUpdate, gc_wii_apploader_callback_register_update};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GcWiiApploaderCallbackExpectation {
    callback_word_address: u32,
    expected_callback_entry_point_address: u32,
    callback_register_update: GcWiiApploaderCallbackRegisterUpdate,
}

impl GcWiiApploaderCallbackExpectation {
    pub const fn new(
        callback_word_address: u32,
        expected_callback_entry_point_address: u32,
        callback_register_update: GcWiiApploaderCallbackRegisterUpdate,
    ) -> Self {
        Self {
            callback_word_address,
            expected_callback_entry_point_address,
            callback_register_update,
        }
    }

    pub const fn callback_word_address(self) -> u32 {
        self.callback_word_address
    }

    pub const fn expected_callback_entry_point_address(self) -> u32 {
        self.expected_callback_entry_point_address
    }

    pub const fn callback_register_update(self) -> GcWiiApploaderCallbackRegisterUpdate {
        self.callback_register_update
    }
}

pub fn gc_wii_apploader_callback_expectation<Surface>(
    apploader_bootstrap_surface: &Surface,
    callback_kind: GcWiiApploaderCallbackKind,
    init_function_address: u32,
    main_function_address: u32,
    close_function_address: u32,
) -> GcWiiApploaderCallbackExpectation
where
    Surface: GcWiiApploaderBootstrapSurface,
{
    let callback_register_update = gc_wii_apploader_callback_register_update(apploader_bootstrap_surface, callback_kind);

    match callback_kind {
        GcWiiApploaderCallbackKind::Entry => GcWiiApploaderCallbackExpectation::new(0, 0, callback_register_update),
        GcWiiApploaderCallbackKind::Init => GcWiiApploaderCallbackExpectation::new(
            apploader_bootstrap_surface.init_function_pointer_address(),
            init_function_address,
            callback_register_update,
        ),
        GcWiiApploaderCallbackKind::Main => GcWiiApploaderCallbackExpectation::new(
            apploader_bootstrap_surface.main_function_pointer_address(),
            main_function_address,
            callback_register_update,
        ),
        GcWiiApploaderCallbackKind::Close => GcWiiApploaderCallbackExpectation::new(
            apploader_bootstrap_surface.close_function_pointer_address(),
            close_function_address,
            callback_register_update,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::{GcWiiApploaderCallbackExpectation, gc_wii_apploader_callback_expectation};
    use crate::{GcWiiApploaderBootstrapSurface, GcWiiApploaderCallbackKind, GcWiiApploaderCallbackRegisterUpdate};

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
    fn builds_entry_callback_expectations_without_a_callback_word() {
        let callback_expectation = gc_wii_apploader_callback_expectation(
            &TestApploaderBootstrapSurface,
            GcWiiApploaderCallbackKind::Entry,
            0x8120_0040,
            0x8120_0060,
            0x8120_00A0,
        );

        assert_eq!(
            callback_expectation,
            GcWiiApploaderCallbackExpectation::new(
                0,
                0,
                GcWiiApploaderCallbackRegisterUpdate::new(Some(0x8000_3100), Some(0x8000_3104), Some(0x8000_3108)),
            )
        );
    }

    #[test]
    fn builds_main_callback_expectations_from_the_shared_surface_and_function_table_values() {
        let callback_expectation = gc_wii_apploader_callback_expectation(
            &TestApploaderBootstrapSurface,
            GcWiiApploaderCallbackKind::Main,
            0x8120_0040,
            0x8120_0060,
            0x8120_00A0,
        );

        assert_eq!(
            callback_expectation,
            GcWiiApploaderCallbackExpectation::new(
                0x8000_3104,
                0x8120_0060,
                GcWiiApploaderCallbackRegisterUpdate::new(Some(0x8130_0004), Some(0x8130_0008), Some(0x8130_000C)),
            )
        );
    }

    #[test]
    fn builds_close_callback_expectations_without_argument_register_updates() {
        let callback_expectation = gc_wii_apploader_callback_expectation(
            &TestApploaderBootstrapSurface,
            GcWiiApploaderCallbackKind::Close,
            0x8120_0040,
            0x8120_0060,
            0x8120_00A0,
        );

        assert_eq!(
            callback_expectation,
            GcWiiApploaderCallbackExpectation::new(0x8000_3108, 0x8120_00A0, GcWiiApploaderCallbackRegisterUpdate::default())
        );
    }
}
