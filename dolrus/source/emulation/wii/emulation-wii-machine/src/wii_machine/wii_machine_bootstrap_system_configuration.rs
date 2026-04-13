use common_errors::DolrusError;
use emulation_wii_loader::WiiBootstrapSystemConfiguration;

use super::wii_machine_bootstrap_low_memory::{
    WII_MACHINE_APPLOADER_STATE_WORD_ADDRESS, WII_MACHINE_ARENA_LOW_WORD_ADDRESS, WII_MACHINE_ARENA_LOW_WORD_VALUE, WII_MACHINE_BOARD_MODEL_WORD_ADDRESS,
    WII_MACHINE_BOOT_FLAGS_WORD_ADDRESS, WII_MACHINE_BOOT_FLAGS_WORD_VALUE, WII_MACHINE_BOOT_PROGRAM_START_WORD_ADDRESS,
    WII_MACHINE_BOOT_PROGRAM_START_WORD_VALUE, WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_ADDRESS, WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_VALUE,
    WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS, WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_VALUE, WII_MACHINE_BUS_CLOCK_WORD_ADDRESS,
    WII_MACHINE_BUS_CLOCK_WORD_VALUE, WII_MACHINE_CONSOLE_TYPE_HALFWORD_ADDRESS, WII_MACHINE_CPU_CLOCK_WORD_ADDRESS, WII_MACHINE_CPU_CLOCK_WORD_VALUE,
    WII_MACHINE_DEBUG_CONSOLE_TYPE_HALFWORD_VALUE, WII_MACHINE_EXI_WORD_0_ADDRESS, WII_MACHINE_EXI_WORD_1_ADDRESS, WII_MACHINE_MEM1_SIZE_BYTES,
    WII_MACHINE_MEM1_SIZE_WORD_ADDRESS, WII_MACHINE_OS_INIT_BYTE_ADDRESS, WII_MACHINE_OS_INIT_BYTE_VALUE, WII_MACHINE_PAD_INIT_HALFWORD_ADDRESS,
    WII_MACHINE_RETAIL_BOARD_MODEL_WORD_VALUE, WII_MACHINE_SIMULATED_MEM1_SIZE_WORD_ADDRESS, WII_MACHINE_THREAD_INIT_WORD_ADDRESS,
    WII_MACHINE_THREAD_INIT_WORD_VALUE, WII_MACHINE_TIME_WORD_ADDRESS, WII_MACHINE_TV_MODE_WORD_ADDRESS, WII_MACHINE_UNKNOWN_BOOT_WORD_ADDRESS,
    WII_MACHINE_UNKNOWN_BOOT_WORD_VALUE,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn read_bootstrap_system_configuration_from_low_memory_values(
    booted_from_bootrom_magic_word_value: u32,
    boot_flags_word_value: u32,
    mem1_size_word_value: u32,
    board_model_word_value: u32,
    arena_low_word_value: u32,
    tv_mode_word_value: u32,
    thread_init_word_value: u32,
    simulated_mem1_size_word_value: u32,
    boot_program_start_word_value: u32,
    bus_clock_word_value: u32,
    cpu_clock_word_value: u32,
    exi_word_0_value: u32,
    exi_word_1_value: u32,
    unknown_boot_word_value: u32,
    time_word_value: u32,
    apploader_state_word_value: u32,
    pad_init_halfword_value: u16,
    console_type_halfword_value: u16,
    os_init_byte_value: u8,
    boot_program_version_halfword_value: u16,
) -> Result<WiiBootstrapSystemConfiguration, DolrusError> {
    validate_u32_word_equals(
        WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS,
        booted_from_bootrom_magic_word_value,
        WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_VALUE,
        "booted-from-bootrom magic",
    )?;
    validate_u32_word_equals(
        WII_MACHINE_BOOT_FLAGS_WORD_ADDRESS,
        boot_flags_word_value,
        WII_MACHINE_BOOT_FLAGS_WORD_VALUE,
        "boot flags",
    )?;
    if mem1_size_word_value != simulated_mem1_size_word_value {
        return Err(DolrusError::new(format!(
            "wii machine low-memory MEM1 size word at 0x{WII_MACHINE_MEM1_SIZE_WORD_ADDRESS:08X} has 0x{mem1_size_word_value:08X} but the simulated MEM1 size word at 0x{WII_MACHINE_SIMULATED_MEM1_SIZE_WORD_ADDRESS:08X} has 0x{simulated_mem1_size_word_value:08X}"
        )));
    }
    validate_u32_word_equals(
        WII_MACHINE_MEM1_SIZE_WORD_ADDRESS,
        mem1_size_word_value,
        WII_MACHINE_MEM1_SIZE_BYTES,
        "MEM1 size",
    )?;
    validate_u32_word_equals(
        WII_MACHINE_BOARD_MODEL_WORD_ADDRESS,
        board_model_word_value,
        WII_MACHINE_RETAIL_BOARD_MODEL_WORD_VALUE,
        "board model",
    )?;
    validate_u32_word_equals(
        WII_MACHINE_ARENA_LOW_WORD_ADDRESS,
        arena_low_word_value,
        WII_MACHINE_ARENA_LOW_WORD_VALUE,
        "arena low",
    )?;
    if tv_mode_word_value > 1 {
        return Err(DolrusError::new(format!(
            "wii machine low-memory TV mode word at 0x{WII_MACHINE_TV_MODE_WORD_ADDRESS:08X} has unsupported value 0x{tv_mode_word_value:08X}"
        )));
    }
    validate_u32_word_equals(
        WII_MACHINE_THREAD_INIT_WORD_ADDRESS,
        thread_init_word_value,
        WII_MACHINE_THREAD_INIT_WORD_VALUE,
        "thread init",
    )?;
    validate_u32_word_equals(
        WII_MACHINE_BOOT_PROGRAM_START_WORD_ADDRESS,
        boot_program_start_word_value,
        WII_MACHINE_BOOT_PROGRAM_START_WORD_VALUE,
        "boot program start",
    )?;
    validate_u32_word_equals(
        WII_MACHINE_BUS_CLOCK_WORD_ADDRESS,
        bus_clock_word_value,
        WII_MACHINE_BUS_CLOCK_WORD_VALUE,
        "bus clock",
    )?;
    validate_u32_word_equals(
        WII_MACHINE_CPU_CLOCK_WORD_ADDRESS,
        cpu_clock_word_value,
        WII_MACHINE_CPU_CLOCK_WORD_VALUE,
        "cpu clock",
    )?;
    validate_u32_word_equals(WII_MACHINE_EXI_WORD_0_ADDRESS, exi_word_0_value, 0, "EXI word 0")?;
    validate_u32_word_equals(WII_MACHINE_EXI_WORD_1_ADDRESS, exi_word_1_value, 0, "EXI word 1")?;
    validate_u32_word_equals(
        WII_MACHINE_UNKNOWN_BOOT_WORD_ADDRESS,
        unknown_boot_word_value,
        WII_MACHINE_UNKNOWN_BOOT_WORD_VALUE,
        "unknown boot word",
    )?;
    validate_u32_word_equals(WII_MACHINE_TIME_WORD_ADDRESS, time_word_value, 0, "time word")?;
    validate_u32_word_equals(WII_MACHINE_APPLOADER_STATE_WORD_ADDRESS, apploader_state_word_value, 0, "apploader state")?;
    validate_u16_halfword_equals(WII_MACHINE_PAD_INIT_HALFWORD_ADDRESS, pad_init_halfword_value, 0, "pad init")?;
    validate_u16_halfword_equals(
        WII_MACHINE_CONSOLE_TYPE_HALFWORD_ADDRESS,
        console_type_halfword_value,
        WII_MACHINE_DEBUG_CONSOLE_TYPE_HALFWORD_VALUE,
        "console type",
    )?;
    validate_u8_byte_equals(WII_MACHINE_OS_INIT_BYTE_ADDRESS, os_init_byte_value, WII_MACHINE_OS_INIT_BYTE_VALUE, "OS init")?;
    validate_u16_halfword_equals(
        WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_ADDRESS,
        boot_program_version_halfword_value,
        WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_VALUE,
        "boot program version",
    )?;

    Ok(WiiBootstrapSystemConfiguration::new(
        booted_from_bootrom_magic_word_value,
        boot_flags_word_value,
        mem1_size_word_value,
        board_model_word_value,
        arena_low_word_value,
        tv_mode_word_value,
        thread_init_word_value,
        boot_program_start_word_value,
        bus_clock_word_value,
        cpu_clock_word_value,
        exi_word_0_value,
        exi_word_1_value,
        unknown_boot_word_value,
        time_word_value,
        apploader_state_word_value,
        pad_init_halfword_value,
        console_type_halfword_value,
        os_init_byte_value,
        boot_program_version_halfword_value,
    ))
}

pub(super) fn validate_bootstrap_system_configuration_matches_retained_state(
    configuration: WiiBootstrapSystemConfiguration,
    retained_configuration: WiiBootstrapSystemConfiguration,
) -> Result<WiiBootstrapSystemConfiguration, DolrusError> {
    if configuration.mem1_size_bytes() != retained_configuration.mem1_size_bytes() {
        return Err(DolrusError::new(format!(
            "wii machine low-memory MEM1 size word at 0x{WII_MACHINE_MEM1_SIZE_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
            configuration.mem1_size_bytes(),
            retained_configuration.mem1_size_bytes(),
        )));
    }
    if configuration.board_model_word_value() != retained_configuration.board_model_word_value() {
        return Err(DolrusError::new(format!(
            "wii machine low-memory board model word at 0x{WII_MACHINE_BOARD_MODEL_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
            configuration.board_model_word_value(),
            retained_configuration.board_model_word_value(),
        )));
    }
    if configuration.tv_mode_word_value() != retained_configuration.tv_mode_word_value() {
        return Err(DolrusError::new(format!(
            "wii machine low-memory TV mode word at 0x{WII_MACHINE_TV_MODE_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
            configuration.tv_mode_word_value(),
            retained_configuration.tv_mode_word_value(),
        )));
    }
    if configuration.thread_init_word_value() != retained_configuration.thread_init_word_value() {
        return Err(DolrusError::new(format!(
            "wii machine low-memory thread init word at 0x{WII_MACHINE_THREAD_INIT_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
            configuration.thread_init_word_value(),
            retained_configuration.thread_init_word_value(),
        )));
    }
    if configuration.boot_program_start_word_value() != retained_configuration.boot_program_start_word_value() {
        return Err(DolrusError::new(format!(
            "wii machine low-memory boot program start word at 0x{WII_MACHINE_BOOT_PROGRAM_START_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
            configuration.boot_program_start_word_value(),
            retained_configuration.boot_program_start_word_value(),
        )));
    }
    if configuration.bus_clock_word_value() != retained_configuration.bus_clock_word_value() {
        return Err(DolrusError::new(format!(
            "wii machine low-memory bus clock word at 0x{WII_MACHINE_BUS_CLOCK_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
            configuration.bus_clock_word_value(),
            retained_configuration.bus_clock_word_value(),
        )));
    }
    if configuration.cpu_clock_word_value() != retained_configuration.cpu_clock_word_value() {
        return Err(DolrusError::new(format!(
            "wii machine low-memory cpu clock word at 0x{WII_MACHINE_CPU_CLOCK_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
            configuration.cpu_clock_word_value(),
            retained_configuration.cpu_clock_word_value(),
        )));
    }
    if configuration.console_type_halfword_value() != retained_configuration.console_type_halfword_value() {
        return Err(DolrusError::new(format!(
            "wii machine low-memory console type halfword at 0x{WII_MACHINE_CONSOLE_TYPE_HALFWORD_ADDRESS:08X} has 0x{:04X} but the retained typed configuration expects 0x{:04X}",
            configuration.console_type_halfword_value(),
            retained_configuration.console_type_halfword_value(),
        )));
    }
    if configuration.boot_program_version_halfword_value() != retained_configuration.boot_program_version_halfword_value() {
        return Err(DolrusError::new(format!(
            "wii machine low-memory boot program version halfword at 0x{WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_ADDRESS:08X} has 0x{:04X} but the retained typed configuration expects 0x{:04X}",
            configuration.boot_program_version_halfword_value(),
            retained_configuration.boot_program_version_halfword_value(),
        )));
    }

    Ok(configuration)
}

fn validate_u32_word_equals(
    address: u32,
    actual_value: u32,
    expected_value: u32,
    label: &str,
) -> Result<(), DolrusError> {
    if actual_value != expected_value {
        return Err(DolrusError::new(format!(
            "wii machine low-memory {label} word at 0x{address:08X} has 0x{actual_value:08X} instead of 0x{expected_value:08X}"
        )));
    }

    Ok(())
}

fn validate_u16_halfword_equals(
    address: u32,
    actual_value: u16,
    expected_value: u16,
    label: &str,
) -> Result<(), DolrusError> {
    if actual_value != expected_value {
        return Err(DolrusError::new(format!(
            "wii machine low-memory {label} halfword at 0x{address:08X} has 0x{actual_value:04X} instead of 0x{expected_value:04X}"
        )));
    }

    Ok(())
}

fn validate_u8_byte_equals(
    address: u32,
    actual_value: u8,
    expected_value: u8,
    label: &str,
) -> Result<(), DolrusError> {
    if actual_value != expected_value {
        return Err(DolrusError::new(format!(
            "wii machine low-memory {label} byte at 0x{address:08X} has 0x{actual_value:02X} instead of 0x{expected_value:02X}"
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use emulation_wii_loader::WiiBootstrapSystemConfiguration;

    use super::{read_bootstrap_system_configuration_from_low_memory_values, validate_bootstrap_system_configuration_matches_retained_state};

    #[test]
    fn reconstructs_a_typed_bootstrap_system_configuration_from_seeded_low_memory_values() {
        let configuration = read_bootstrap_system_configuration_from_low_memory_values(
            0x0D15_EA5E,
            1,
            0x0180_0000,
            0x23,
            0,
            1,
            0x8008_F7B8,
            0x0180_0000,
            0x8179_B500,
            0x0E7B_E2C0,
            0x2B73_A840,
            0,
            0,
            0xFFFF_FFFF,
            0,
            0,
            0,
            0x8201,
            0x80,
            0x0113,
        )
        .unwrap();

        assert_eq!(
            configuration,
            WiiBootstrapSystemConfiguration::new(
                0x0D15_EA5E,
                1,
                0x0180_0000,
                0x23,
                0,
                1,
                0x8008_F7B8,
                0x8179_B500,
                0x0E7B_E2C0,
                0x2B73_A840,
                0,
                0,
                0xFFFF_FFFF,
                0,
                0,
                0,
                0x8201,
                0x80,
                0x0113,
            )
        );
    }

    #[test]
    fn rejects_mem1_size_words_that_drift_out_of_sync() {
        let configuration_error = read_bootstrap_system_configuration_from_low_memory_values(
            0x0D15_EA5E,
            1,
            0x0180_0000,
            0x23,
            0,
            1,
            0x8008_F7B8,
            0x0170_0000,
            0x8179_B500,
            0x0E7B_E2C0,
            0x2B73_A840,
            0,
            0,
            0xFFFF_FFFF,
            0,
            0,
            0,
            0x8201,
            0x80,
            0x0113,
        )
        .unwrap_err();

        assert_eq!(
            configuration_error.message(),
            "wii machine low-memory MEM1 size word at 0x80000028 has 0x01800000 but the simulated MEM1 size word at 0x800000F0 has 0x01700000"
        );
    }

    #[test]
    fn rejects_tv_mode_words_outside_the_supported_bootstrap_range() {
        let configuration_error = read_bootstrap_system_configuration_from_low_memory_values(
            0x0D15_EA5E,
            1,
            0x0180_0000,
            0x23,
            0,
            2,
            0x8008_F7B8,
            0x0180_0000,
            0x8179_B500,
            0x0E7B_E2C0,
            0x2B73_A840,
            0,
            0,
            0xFFFF_FFFF,
            0,
            0,
            0,
            0x8201,
            0x80,
            0x0113,
        )
        .unwrap_err();

        assert_eq!(
            configuration_error.message(),
            "wii machine low-memory TV mode word at 0x800000CC has unsupported value 0x00000002"
        );
    }

    #[test]
    fn rejects_retained_tv_mode_drift() {
        let configuration_error = validate_bootstrap_system_configuration_matches_retained_state(
            WiiBootstrapSystemConfiguration::new(
                0x0D15_EA5E,
                1,
                0x0180_0000,
                0x23,
                0,
                0,
                0x8008_F7B8,
                0x8179_B500,
                0x0E7B_E2C0,
                0x2B73_A840,
                0,
                0,
                0xFFFF_FFFF,
                0,
                0,
                0,
                0x8201,
                0x80,
                0x0113,
            ),
            WiiBootstrapSystemConfiguration::new(
                0x0D15_EA5E,
                1,
                0x0180_0000,
                0x23,
                0,
                1,
                0x8008_F7B8,
                0x8179_B500,
                0x0E7B_E2C0,
                0x2B73_A840,
                0,
                0,
                0xFFFF_FFFF,
                0,
                0,
                0,
                0x8201,
                0x80,
                0x0113,
            ),
        )
        .unwrap_err();

        assert_eq!(
            configuration_error.message(),
            "wii machine low-memory TV mode word at 0x800000CC has 0x00000000 but the retained typed configuration expects 0x00000001"
        );
    }
}
