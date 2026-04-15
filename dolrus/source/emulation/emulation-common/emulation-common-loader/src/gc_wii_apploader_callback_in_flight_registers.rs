use common_errors::DolrusError;

use crate::{GcWiiApploaderCallbackKind, GcWiiApploaderCallbackRegisterUpdate};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GcWiiApploaderCallbackInFlightRegisters<'registers> {
    machine_label: &'registers str,
    callback_kind: GcWiiApploaderCallbackKind,
    link_register_name: &'registers str,
    first_argument_register_name: &'registers str,
    second_argument_register_name: &'registers str,
    third_argument_register_name: &'registers str,
    first_argument_register_value: u32,
    second_argument_register_value: u32,
    third_argument_register_value: u32,
    call_return_value_is_available: bool,
    link_register_value: u32,
    program_counter: u32,
    callback_word_address: u32,
    expected_callback_entry_point_address: u32,
    callback_register_update: GcWiiApploaderCallbackRegisterUpdate,
}

impl<'registers> GcWiiApploaderCallbackInFlightRegisters<'registers> {
    pub const fn new(
        machine_label: &'registers str,
        callback_kind: GcWiiApploaderCallbackKind,
        link_register_name: &'registers str,
        first_argument_register_name: &'registers str,
        second_argument_register_name: &'registers str,
        third_argument_register_name: &'registers str,
        first_argument_register_value: u32,
        second_argument_register_value: u32,
        third_argument_register_value: u32,
        call_return_value_is_available: bool,
        link_register_value: u32,
        program_counter: u32,
        callback_word_address: u32,
        expected_callback_entry_point_address: u32,
        callback_register_update: GcWiiApploaderCallbackRegisterUpdate,
    ) -> Self {
        Self {
            machine_label,
            callback_kind,
            link_register_name,
            first_argument_register_name,
            second_argument_register_name,
            third_argument_register_name,
            first_argument_register_value,
            second_argument_register_value,
            third_argument_register_value,
            call_return_value_is_available,
            link_register_value,
            program_counter,
            callback_word_address,
            expected_callback_entry_point_address,
            callback_register_update,
        }
    }
}

pub fn validate_gc_wii_apploader_callback_in_flight_registers(registers: GcWiiApploaderCallbackInFlightRegisters<'_>) -> Result<(), DolrusError> {
    if registers.link_register_value != 0 {
        return Err(DolrusError::new(format!(
            "{} apploader callback state {} has 0x{:08X} instead of 0x00000000",
            registers.machine_label, registers.link_register_name, registers.link_register_value
        )));
    }
    if registers.call_return_value_is_available {
        return Err(DolrusError::new(format!(
            "{} apploader {} callback state must not expose a completed return value in {} while the callback is still in flight",
            registers.machine_label,
            registers.callback_kind.as_str(),
            registers.first_argument_register_name
        )));
    }

    match registers.callback_kind {
        GcWiiApploaderCallbackKind::Entry => {
            if registers.program_counter == 0 {
                return Err(DolrusError::new(format!(
                    "{} apploader entry callback state program counter is 0x00000000 instead of a staged nonzero entry address",
                    registers.machine_label
                )));
            }
            validate_callback_register_update(registers)?;
        }
        GcWiiApploaderCallbackKind::Init | GcWiiApploaderCallbackKind::Main => {
            validate_populated_callback_word(registers)?;
            validate_callback_entry_point(registers)?;
            validate_callback_register_update(registers)?;
        }
        GcWiiApploaderCallbackKind::Close => {
            validate_populated_callback_word(registers)?;
            validate_callback_entry_point(registers)?;
        }
    }

    Ok(())
}

fn validate_populated_callback_word(registers: GcWiiApploaderCallbackInFlightRegisters<'_>) -> Result<(), DolrusError> {
    if registers.expected_callback_entry_point_address == 0 {
        return Err(DolrusError::new(format!(
            "{} apploader {} function word at 0x{:08X} is still zero even though the current phase is {}",
            registers.machine_label,
            registers.callback_kind.as_str(),
            registers.callback_word_address,
            registers.callback_kind.as_str()
        )));
    }

    Ok(())
}

fn validate_callback_entry_point(registers: GcWiiApploaderCallbackInFlightRegisters<'_>) -> Result<(), DolrusError> {
    if registers.program_counter != registers.expected_callback_entry_point_address {
        return Err(DolrusError::new(format!(
            "{} apploader {} callback state program counter has 0x{:08X} but the staged callback entry point is 0x{:08X}",
            registers.machine_label,
            registers.callback_kind.as_str(),
            registers.program_counter,
            registers.expected_callback_entry_point_address
        )));
    }

    Ok(())
}

fn validate_callback_register_update(registers: GcWiiApploaderCallbackInFlightRegisters<'_>) -> Result<(), DolrusError> {
    if let Some(expected_register_value) = registers
        .callback_register_update
        .first_argument_register_value()
    {
        validate_argument_register_value(
            registers.machine_label,
            registers.callback_kind,
            registers.first_argument_register_name,
            registers.first_argument_register_value,
            expected_register_value,
        )?;
    }
    if let Some(expected_register_value) = registers
        .callback_register_update
        .second_argument_register_value()
    {
        validate_argument_register_value(
            registers.machine_label,
            registers.callback_kind,
            registers.second_argument_register_name,
            registers.second_argument_register_value,
            expected_register_value,
        )?;
    }
    if let Some(expected_register_value) = registers
        .callback_register_update
        .third_argument_register_value()
    {
        validate_argument_register_value(
            registers.machine_label,
            registers.callback_kind,
            registers.third_argument_register_name,
            registers.third_argument_register_value,
            expected_register_value,
        )?;
    }

    Ok(())
}

fn validate_argument_register_value(
    machine_label: &str,
    callback_kind: GcWiiApploaderCallbackKind,
    register_name: &str,
    register_value: u32,
    expected_register_value: u32,
) -> Result<(), DolrusError> {
    if register_value != expected_register_value {
        return Err(DolrusError::new(format!(
            "{machine_label} apploader {} callback state {register_name} has 0x{register_value:08X} instead of 0x{expected_register_value:08X}",
            callback_kind.as_str()
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{GcWiiApploaderCallbackInFlightRegisters, validate_gc_wii_apploader_callback_in_flight_registers};
    use crate::{GcWiiApploaderCallbackKind, GcWiiApploaderCallbackRegisterUpdate};

    fn build_main_callback_registers() -> GcWiiApploaderCallbackInFlightRegisters<'static> {
        GcWiiApploaderCallbackInFlightRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Main,
            "link register",
            "r3",
            "r4",
            "r5",
            0x8130_0004,
            0x8130_0008,
            0x8130_000C,
            false,
            0,
            0x8120_0060,
            0x8130_0004,
            0x8120_0060,
            GcWiiApploaderCallbackRegisterUpdate::new(Some(0x8130_0004), Some(0x8130_0008), Some(0x8130_000C)),
        )
    }

    #[test]
    fn validates_entry_callback_registers() {
        validate_gc_wii_apploader_callback_in_flight_registers(GcWiiApploaderCallbackInFlightRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Entry,
            "link register",
            "r3",
            "r4",
            "r5",
            0x8000_3100,
            0x8000_3104,
            0x8000_3108,
            false,
            0,
            0x8120_0000,
            0,
            0,
            GcWiiApploaderCallbackRegisterUpdate::new(Some(0x8000_3100), Some(0x8000_3104), Some(0x8000_3108)),
        ))
        .unwrap();
    }

    #[test]
    fn validates_main_callback_registers() {
        validate_gc_wii_apploader_callback_in_flight_registers(build_main_callback_registers()).unwrap();
    }

    #[test]
    fn rejects_a_nonzero_link_register() {
        let validation_error = validate_gc_wii_apploader_callback_in_flight_registers(GcWiiApploaderCallbackInFlightRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Init,
            "link register",
            "r3",
            "r4",
            "r5",
            0x8130_0000,
            0x8000_4004,
            0x8000_4008,
            false,
            4,
            0x8120_0040,
            0x8130_0000,
            0x8120_0040,
            GcWiiApploaderCallbackRegisterUpdate::new(Some(0x8130_0000), None, None),
        ))
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "test machine apploader callback state link register has 0x00000004 instead of 0x00000000"
        );
    }

    #[test]
    fn rejects_an_exposed_completed_return_value() {
        let validation_error = validate_gc_wii_apploader_callback_in_flight_registers(GcWiiApploaderCallbackInFlightRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Main,
            "link register",
            "r3",
            "r4",
            "r5",
            0x8130_0004,
            0x8130_0008,
            0x8130_000C,
            true,
            0,
            0x8120_0060,
            0x8130_0004,
            0x8120_0060,
            GcWiiApploaderCallbackRegisterUpdate::new(Some(0x8130_0004), Some(0x8130_0008), Some(0x8130_000C)),
        ))
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "test machine apploader main callback state must not expose a completed return value in r3 while the callback is still in flight"
        );
    }

    #[test]
    fn rejects_a_zero_entry_program_counter() {
        let validation_error = validate_gc_wii_apploader_callback_in_flight_registers(GcWiiApploaderCallbackInFlightRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Entry,
            "link register",
            "r3",
            "r4",
            "r5",
            0x8000_3100,
            0x8000_3104,
            0x8000_3108,
            false,
            0,
            0,
            0,
            0,
            GcWiiApploaderCallbackRegisterUpdate::new(Some(0x8000_3100), Some(0x8000_3104), Some(0x8000_3108)),
        ))
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "test machine apploader entry callback state program counter is 0x00000000 instead of a staged nonzero entry address"
        );
    }

    #[test]
    fn rejects_an_unpopulated_main_function_word() {
        let validation_error = validate_gc_wii_apploader_callback_in_flight_registers(GcWiiApploaderCallbackInFlightRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Main,
            "link register",
            "r3",
            "r4",
            "r5",
            0x8130_0004,
            0x8130_0008,
            0x8130_000C,
            false,
            0,
            0x8120_0060,
            0x8130_0004,
            0,
            GcWiiApploaderCallbackRegisterUpdate::new(Some(0x8130_0004), Some(0x8130_0008), Some(0x8130_000C)),
        ))
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "test machine apploader main function word at 0x81300004 is still zero even though the current phase is main"
        );
    }

    #[test]
    fn rejects_a_drifted_close_program_counter() {
        let validation_error = validate_gc_wii_apploader_callback_in_flight_registers(GcWiiApploaderCallbackInFlightRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Close,
            "link register",
            "r3",
            "r4",
            "r5",
            0,
            0,
            0,
            false,
            0,
            0x8120_00A4,
            0x8130_0008,
            0x8120_00A0,
            GcWiiApploaderCallbackRegisterUpdate::new(None, None, None),
        ))
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "test machine apploader close callback state program counter has 0x812000A4 but the staged callback entry point is 0x812000A0"
        );
    }

    #[test]
    fn rejects_a_drifted_main_transfer_length_pointer_argument() {
        let validation_error = validate_gc_wii_apploader_callback_in_flight_registers(GcWiiApploaderCallbackInFlightRegisters::new(
            "test machine",
            GcWiiApploaderCallbackKind::Main,
            "link register",
            "r3",
            "r4",
            "r5",
            0x8130_0004,
            0x8130_0010,
            0x8130_000C,
            false,
            0,
            0x8120_0060,
            0x8130_0004,
            0x8120_0060,
            GcWiiApploaderCallbackRegisterUpdate::new(Some(0x8130_0004), Some(0x8130_0008), Some(0x8130_000C)),
        ))
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "test machine apploader main callback state r4 has 0x81300010 instead of 0x81300008"
        );
    }
}
