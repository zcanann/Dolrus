use common_errors::DolrusError;

use crate::GcWiiApploaderCallbackKind;

const GC_WII_APPLOADER_CALLBACK_RETURN_ADDRESS: u32 = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GcWiiApploaderCallbackCompletionRegisters<'a> {
    machine_label: &'a str,
    callback_kind: GcWiiApploaderCallbackKind,
    return_value_register_name: &'a str,
    return_value_register_value: u32,
    call_return_value_is_available: bool,
    link_register_value: u32,
    program_counter: u32,
}

impl<'a> GcWiiApploaderCallbackCompletionRegisters<'a> {
    pub const fn new(
        machine_label: &'a str,
        callback_kind: GcWiiApploaderCallbackKind,
        return_value_register_name: &'a str,
        return_value_register_value: u32,
        call_return_value_is_available: bool,
        link_register_value: u32,
        program_counter: u32,
    ) -> Self {
        Self {
            machine_label,
            callback_kind,
            return_value_register_name,
            return_value_register_value,
            call_return_value_is_available,
            link_register_value,
            program_counter,
        }
    }

    pub fn callback_return_value(self) -> Option<u32> {
        self.call_return_value_is_available
            .then_some(self.return_value_register_value)
    }
}

pub fn validate_gc_wii_apploader_callback_completion_registers(registers: GcWiiApploaderCallbackCompletionRegisters<'_>) -> Result<Option<u32>, DolrusError> {
    if registers.link_register_value != GC_WII_APPLOADER_CALLBACK_RETURN_ADDRESS {
        return Err(DolrusError::new(format!(
            "{} apploader callback completion state link register has 0x{:08X} instead of 0x{:08X}",
            registers.machine_label, registers.link_register_value, GC_WII_APPLOADER_CALLBACK_RETURN_ADDRESS
        )));
    }
    if registers.program_counter != GC_WII_APPLOADER_CALLBACK_RETURN_ADDRESS {
        return Err(DolrusError::new(format!(
            "{} apploader {} callback completion state program counter has 0x{:08X} instead of the callback return address 0x{:08X}",
            registers.machine_label,
            registers.callback_kind.as_str(),
            registers.program_counter,
            GC_WII_APPLOADER_CALLBACK_RETURN_ADDRESS
        )));
    }

    let return_value_is_required = matches!(registers.callback_kind, GcWiiApploaderCallbackKind::Main | GcWiiApploaderCallbackKind::Close);
    if registers.call_return_value_is_available != return_value_is_required {
        let availability_message = if return_value_is_required {
            format!(
                "{} apploader {} callback completion state requires a completed return value in {}",
                registers.machine_label,
                registers.callback_kind.as_str(),
                registers.return_value_register_name
            )
        } else {
            format!(
                "{} apploader {} callback completion state must not expose a completed return value in {}",
                registers.machine_label,
                registers.callback_kind.as_str(),
                registers.return_value_register_name
            )
        };

        return Err(DolrusError::new(availability_message));
    }

    Ok(registers.callback_return_value())
}

#[cfg(test)]
mod tests {
    use super::{GcWiiApploaderCallbackCompletionRegisters, validate_gc_wii_apploader_callback_completion_registers};
    use crate::GcWiiApploaderCallbackKind;

    #[test]
    fn reconstructs_an_optional_return_value_for_entry_callbacks() {
        let callback_return_value = validate_gc_wii_apploader_callback_completion_registers(GcWiiApploaderCallbackCompletionRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Entry,
            "r3",
            0x8120_0040,
            false,
            0,
            0,
        ))
        .unwrap();

        assert_eq!(callback_return_value, None);
    }

    #[test]
    fn reconstructs_an_optional_return_value_for_close_callbacks() {
        let callback_return_value = validate_gc_wii_apploader_callback_completion_registers(GcWiiApploaderCallbackCompletionRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Close,
            "r3",
            0x8000_3100,
            true,
            0,
            0,
        ))
        .unwrap();

        assert_eq!(callback_return_value, Some(0x8000_3100));
    }

    #[test]
    fn rejects_a_nonzero_link_register() {
        let completion_error = validate_gc_wii_apploader_callback_completion_registers(GcWiiApploaderCallbackCompletionRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Init,
            "r3",
            0,
            false,
            4,
            0,
        ))
        .unwrap_err();

        assert_eq!(
            completion_error.message(),
            "test machine apploader callback completion state link register has 0x00000004 instead of 0x00000000"
        );
    }

    #[test]
    fn rejects_a_drifted_program_counter() {
        let completion_error = validate_gc_wii_apploader_callback_completion_registers(GcWiiApploaderCallbackCompletionRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Init,
            "r3",
            0,
            false,
            0,
            4,
        ))
        .unwrap_err();

        assert_eq!(
            completion_error.message(),
            "test machine apploader init callback completion state program counter has 0x00000004 instead of the callback return address 0x00000000"
        );
    }

    #[test]
    fn rejects_a_missing_main_return_value() {
        let completion_error = validate_gc_wii_apploader_callback_completion_registers(GcWiiApploaderCallbackCompletionRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Main,
            "r3",
            1,
            false,
            0,
            0,
        ))
        .unwrap_err();

        assert_eq!(
            completion_error.message(),
            "test machine apploader main callback completion state requires a completed return value in r3"
        );
    }

    #[test]
    fn rejects_an_unexpected_entry_return_value() {
        let completion_error = validate_gc_wii_apploader_callback_completion_registers(GcWiiApploaderCallbackCompletionRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Entry,
            "r3",
            0x8120_0040,
            true,
            0,
            0,
        ))
        .unwrap_err();

        assert_eq!(
            completion_error.message(),
            "test machine apploader entry callback completion state must not expose a completed return value in r3"
        );
    }
}
