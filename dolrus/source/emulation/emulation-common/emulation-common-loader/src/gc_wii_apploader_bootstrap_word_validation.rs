use common_errors::DolrusError;

use crate::GcWiiApploaderBootstrapSurface;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GcWiiApploaderRequiredCallbackFunctions<'a> {
    machine_label: &'a str,
    phase_label: &'a str,
    init_function_address: u32,
    main_function_address: u32,
    close_function_address: u32,
    init_function_is_required: bool,
    main_function_is_required: bool,
    close_function_is_required: bool,
}

impl<'a> GcWiiApploaderRequiredCallbackFunctions<'a> {
    pub const fn new(
        machine_label: &'a str,
        phase_label: &'a str,
        init_function_address: u32,
        main_function_address: u32,
        close_function_address: u32,
        init_function_is_required: bool,
        main_function_is_required: bool,
        close_function_is_required: bool,
    ) -> Self {
        Self {
            machine_label,
            phase_label,
            init_function_address,
            main_function_address,
            close_function_address,
            init_function_is_required,
            main_function_is_required,
            close_function_is_required,
        }
    }
}

pub fn validate_gc_wii_apploader_report_stub_word<Surface>(
    machine_label: &str,
    apploader_bootstrap_surface: &Surface,
    report_stub_word_value: u32,
) -> Result<(), DolrusError>
where
    Surface: GcWiiApploaderBootstrapSurface,
{
    if report_stub_word_value != apploader_bootstrap_surface.report_stub_word_value() {
        return Err(DolrusError::new(format!(
            "{machine_label} apploader report stub word at 0x{:08X} has 0x{report_stub_word_value:08X} instead of 0x{:08X}",
            apploader_bootstrap_surface.report_stub_address(),
            apploader_bootstrap_surface.report_stub_word_value()
        )));
    }

    Ok(())
}

pub fn validate_gc_wii_apploader_required_callback_functions<Surface>(
    apploader_bootstrap_surface: &Surface,
    required_callback_functions: GcWiiApploaderRequiredCallbackFunctions<'_>,
) -> Result<(), DolrusError>
where
    Surface: GcWiiApploaderBootstrapSurface,
{
    validate_populated_callback_word(
        required_callback_functions.machine_label,
        required_callback_functions.phase_label,
        apploader_bootstrap_surface.init_function_pointer_address(),
        required_callback_functions.init_function_address,
        "init",
        required_callback_functions.init_function_is_required,
    )?;
    validate_populated_callback_word(
        required_callback_functions.machine_label,
        required_callback_functions.phase_label,
        apploader_bootstrap_surface.main_function_pointer_address(),
        required_callback_functions.main_function_address,
        "main",
        required_callback_functions.main_function_is_required,
    )?;
    validate_populated_callback_word(
        required_callback_functions.machine_label,
        required_callback_functions.phase_label,
        apploader_bootstrap_surface.close_function_pointer_address(),
        required_callback_functions.close_function_address,
        "close",
        required_callback_functions.close_function_is_required,
    )?;

    Ok(())
}

fn validate_populated_callback_word(
    machine_label: &str,
    phase_label: &str,
    callback_word_address: u32,
    callback_function_address: u32,
    callback_label: &str,
    callback_is_required: bool,
) -> Result<(), DolrusError> {
    if callback_is_required && callback_function_address == 0 {
        return Err(DolrusError::new(format!(
            "{machine_label} apploader {callback_label} function word at 0x{callback_word_address:08X} is still zero even though the current phase is {phase_label}"
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{GcWiiApploaderRequiredCallbackFunctions, validate_gc_wii_apploader_report_stub_word, validate_gc_wii_apploader_required_callback_functions};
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
    fn accepts_a_matching_report_stub_word() {
        validate_gc_wii_apploader_report_stub_word("test machine", &TestApploaderBootstrapSurface, 0x4E80_0020).unwrap();
    }

    #[test]
    fn rejects_report_stub_drift() {
        let validation_error = validate_gc_wii_apploader_report_stub_word("test machine", &TestApploaderBootstrapSurface, 0x6000_0000).unwrap_err();

        assert_eq!(
            validation_error.message(),
            "test machine apploader report stub word at 0x81300000 has 0x60000000 instead of 0x4E800020"
        );
    }

    #[test]
    fn accepts_callback_words_when_the_required_slots_are_populated() {
        validate_gc_wii_apploader_required_callback_functions(
            &TestApploaderBootstrapSurface,
            GcWiiApploaderRequiredCallbackFunctions::new("test machine", "main-dol-ready", 0x8120_0040, 0x8120_0060, 0x8120_00A0, true, true, true),
        )
        .unwrap();
    }

    #[test]
    fn rejects_a_required_main_callback_word_when_it_is_zero() {
        let validation_error = validate_gc_wii_apploader_required_callback_functions(
            &TestApploaderBootstrapSurface,
            GcWiiApploaderRequiredCallbackFunctions::new("test machine", "main", 0x8120_0040, 0, 0x8120_00A0, true, true, false),
        )
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "test machine apploader main function word at 0x80003104 is still zero even though the current phase is main"
        );
    }

    #[test]
    fn ignores_zero_callback_words_when_the_phase_does_not_require_them() {
        validate_gc_wii_apploader_required_callback_functions(
            &TestApploaderBootstrapSurface,
            GcWiiApploaderRequiredCallbackFunctions::new("test machine", "entry", 0, 0, 0, false, false, false),
        )
        .unwrap();
    }
}
