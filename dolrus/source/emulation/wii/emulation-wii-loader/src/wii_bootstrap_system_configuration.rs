use common_errors::DolrusError;

const WII_BOOTSTRAP_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS: u32 = 0x8000_0020;
const WII_BOOTSTRAP_BOOT_FLAGS_WORD_ADDRESS: u32 = 0x8000_0024;
const WII_BOOTSTRAP_MEM1_SIZE_WORD_ADDRESS: u32 = 0x8000_0028;
const WII_BOOTSTRAP_BOARD_MODEL_WORD_ADDRESS: u32 = 0x8000_002C;
const WII_BOOTSTRAP_ARENA_LOW_WORD_ADDRESS: u32 = 0x8000_0030;
const WII_BOOTSTRAP_TV_MODE_WORD_ADDRESS: u32 = 0x8000_00CC;
const WII_BOOTSTRAP_THREAD_INIT_WORD_ADDRESS: u32 = 0x8000_00E4;
const WII_BOOTSTRAP_SIMULATED_MEM1_SIZE_WORD_ADDRESS: u32 = 0x8000_00F0;
const WII_BOOTSTRAP_BOOT_PROGRAM_START_WORD_ADDRESS: u32 = 0x8000_00F4;
const WII_BOOTSTRAP_BUS_CLOCK_WORD_ADDRESS: u32 = 0x8000_00F8;
const WII_BOOTSTRAP_CPU_CLOCK_WORD_ADDRESS: u32 = 0x8000_00FC;
const WII_BOOTSTRAP_EXI_WORD_0_ADDRESS: u32 = 0x8000_30C0;
const WII_BOOTSTRAP_EXI_WORD_1_ADDRESS: u32 = 0x8000_30C4;
const WII_BOOTSTRAP_UNKNOWN_BOOT_WORD_ADDRESS: u32 = 0x8000_30D8;
const WII_BOOTSTRAP_CONSOLE_TYPE_HALFWORD_ADDRESS: u32 = 0x8000_30E6;
const WII_BOOTSTRAP_APPLOADER_STATE_WORD_ADDRESS: u32 = 0x8000_30F0;
const WII_BOOTSTRAP_OS_INIT_BYTE_ADDRESS: u32 = 0x8000_315C;
const WII_BOOTSTRAP_BOOT_PROGRAM_VERSION_HALFWORD_ADDRESS: u32 = 0x8000_315E;
const WII_BOOTSTRAP_TIME_WORD_ADDRESS: u32 = 0x8000_30DC;
const WII_BOOTSTRAP_PAD_INIT_HALFWORD_ADDRESS: u32 = 0x8000_30E0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiBootstrapSystemConfiguration {
    booted_from_bootrom_magic_word_value: u32,
    boot_flags_word_value: u32,
    mem1_size_bytes: u32,
    board_model_word_value: u32,
    arena_low_word_value: u32,
    tv_mode_word_value: u32,
    thread_init_word_value: u32,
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
}

impl WiiBootstrapSystemConfiguration {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        booted_from_bootrom_magic_word_value: u32,
        boot_flags_word_value: u32,
        mem1_size_bytes: u32,
        board_model_word_value: u32,
        arena_low_word_value: u32,
        tv_mode_word_value: u32,
        thread_init_word_value: u32,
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
    ) -> Self {
        Self {
            booted_from_bootrom_magic_word_value,
            boot_flags_word_value,
            mem1_size_bytes,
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
        }
    }

    pub const fn from_disc_region_code(region_code: char) -> Self {
        Self::new(
            0x0D15_EA5E,
            1,
            0x0180_0000,
            0x23,
            0,
            if matches!(region_code, 'A' | 'E') { 1 } else { 0 },
            0x8008_F7B8,
            0x8179_B500,
            0x0E7B_E2C0,
            0x2B73_A840,
            0,
            0,
            u32::MAX,
            0,
            0,
            0,
            0x8201,
            0x80,
            0x0113,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn from_low_memory_values(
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
    ) -> Result<Self, DolrusError> {
        validate_u32_word_equals(
            WII_BOOTSTRAP_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS,
            booted_from_bootrom_magic_word_value,
            0x0D15_EA5E,
            "booted-from-bootrom magic",
        )?;
        validate_u32_word_equals(WII_BOOTSTRAP_BOOT_FLAGS_WORD_ADDRESS, boot_flags_word_value, 1, "boot flags")?;
        if mem1_size_word_value != simulated_mem1_size_word_value {
            return Err(DolrusError::new(format!(
                "wii machine low-memory MEM1 size word at 0x{WII_BOOTSTRAP_MEM1_SIZE_WORD_ADDRESS:08X} has 0x{mem1_size_word_value:08X} but the simulated MEM1 size word at 0x{WII_BOOTSTRAP_SIMULATED_MEM1_SIZE_WORD_ADDRESS:08X} has 0x{simulated_mem1_size_word_value:08X}"
            )));
        }
        validate_u32_word_equals(WII_BOOTSTRAP_MEM1_SIZE_WORD_ADDRESS, mem1_size_word_value, 0x0180_0000, "MEM1 size")?;
        validate_u32_word_equals(WII_BOOTSTRAP_BOARD_MODEL_WORD_ADDRESS, board_model_word_value, 0x23, "board model")?;
        validate_u32_word_equals(WII_BOOTSTRAP_ARENA_LOW_WORD_ADDRESS, arena_low_word_value, 0, "arena low")?;
        if tv_mode_word_value > 1 {
            return Err(DolrusError::new(format!(
                "wii machine low-memory TV mode word at 0x{WII_BOOTSTRAP_TV_MODE_WORD_ADDRESS:08X} has unsupported value 0x{tv_mode_word_value:08X}"
            )));
        }
        validate_u32_word_equals(WII_BOOTSTRAP_THREAD_INIT_WORD_ADDRESS, thread_init_word_value, 0x8008_F7B8, "thread init")?;
        validate_u32_word_equals(
            WII_BOOTSTRAP_BOOT_PROGRAM_START_WORD_ADDRESS,
            boot_program_start_word_value,
            0x8179_B500,
            "boot program start",
        )?;
        validate_u32_word_equals(WII_BOOTSTRAP_BUS_CLOCK_WORD_ADDRESS, bus_clock_word_value, 0x0E7B_E2C0, "bus clock")?;
        validate_u32_word_equals(WII_BOOTSTRAP_CPU_CLOCK_WORD_ADDRESS, cpu_clock_word_value, 0x2B73_A840, "cpu clock")?;
        validate_u32_word_equals(WII_BOOTSTRAP_EXI_WORD_0_ADDRESS, exi_word_0_value, 0, "EXI word 0")?;
        validate_u32_word_equals(WII_BOOTSTRAP_EXI_WORD_1_ADDRESS, exi_word_1_value, 0, "EXI word 1")?;
        validate_u32_word_equals(WII_BOOTSTRAP_UNKNOWN_BOOT_WORD_ADDRESS, unknown_boot_word_value, u32::MAX, "unknown boot word")?;
        validate_u32_word_equals(WII_BOOTSTRAP_TIME_WORD_ADDRESS, time_word_value, 0, "time word")?;
        validate_u32_word_equals(WII_BOOTSTRAP_APPLOADER_STATE_WORD_ADDRESS, apploader_state_word_value, 0, "apploader state")?;
        validate_u16_halfword_equals(WII_BOOTSTRAP_PAD_INIT_HALFWORD_ADDRESS, pad_init_halfword_value, 0, "pad init")?;
        validate_u16_halfword_equals(WII_BOOTSTRAP_CONSOLE_TYPE_HALFWORD_ADDRESS, console_type_halfword_value, 0x8201, "console type")?;
        validate_u8_byte_equals(WII_BOOTSTRAP_OS_INIT_BYTE_ADDRESS, os_init_byte_value, 0x80, "OS init")?;
        validate_u16_halfword_equals(
            WII_BOOTSTRAP_BOOT_PROGRAM_VERSION_HALFWORD_ADDRESS,
            boot_program_version_halfword_value,
            0x0113,
            "boot program version",
        )?;

        Ok(Self::new(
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

    pub const fn booted_from_bootrom_magic_word_value(self) -> u32 {
        self.booted_from_bootrom_magic_word_value
    }

    pub const fn boot_flags_word_value(self) -> u32 {
        self.boot_flags_word_value
    }

    pub const fn mem1_size_bytes(self) -> u32 {
        self.mem1_size_bytes
    }

    pub const fn board_model_word_value(self) -> u32 {
        self.board_model_word_value
    }

    pub const fn arena_low_word_value(self) -> u32 {
        self.arena_low_word_value
    }

    pub const fn tv_mode_word_value(self) -> u32 {
        self.tv_mode_word_value
    }

    pub const fn thread_init_word_value(self) -> u32 {
        self.thread_init_word_value
    }

    pub const fn boot_program_start_word_value(self) -> u32 {
        self.boot_program_start_word_value
    }

    pub const fn bus_clock_word_value(self) -> u32 {
        self.bus_clock_word_value
    }

    pub const fn cpu_clock_word_value(self) -> u32 {
        self.cpu_clock_word_value
    }

    pub const fn exi_word_0_value(self) -> u32 {
        self.exi_word_0_value
    }

    pub const fn exi_word_1_value(self) -> u32 {
        self.exi_word_1_value
    }

    pub const fn unknown_boot_word_value(self) -> u32 {
        self.unknown_boot_word_value
    }

    pub const fn time_word_value(self) -> u32 {
        self.time_word_value
    }

    pub const fn apploader_state_word_value(self) -> u32 {
        self.apploader_state_word_value
    }

    pub const fn pad_init_halfword_value(self) -> u16 {
        self.pad_init_halfword_value
    }

    pub const fn console_type_halfword_value(self) -> u16 {
        self.console_type_halfword_value
    }

    pub const fn os_init_byte_value(self) -> u8 {
        self.os_init_byte_value
    }

    pub const fn boot_program_version_halfword_value(self) -> u16 {
        self.boot_program_version_halfword_value
    }

    pub fn validate_matches_retained_state(
        self,
        retained_configuration: Self,
    ) -> Result<Self, DolrusError> {
        if self.mem1_size_bytes() != retained_configuration.mem1_size_bytes() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory MEM1 size word at 0x{WII_BOOTSTRAP_MEM1_SIZE_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
                self.mem1_size_bytes(),
                retained_configuration.mem1_size_bytes(),
            )));
        }
        if self.board_model_word_value() != retained_configuration.board_model_word_value() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory board model word at 0x{WII_BOOTSTRAP_BOARD_MODEL_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
                self.board_model_word_value(),
                retained_configuration.board_model_word_value(),
            )));
        }
        if self.tv_mode_word_value() != retained_configuration.tv_mode_word_value() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory TV mode word at 0x{WII_BOOTSTRAP_TV_MODE_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
                self.tv_mode_word_value(),
                retained_configuration.tv_mode_word_value(),
            )));
        }
        if self.thread_init_word_value() != retained_configuration.thread_init_word_value() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory thread init word at 0x{WII_BOOTSTRAP_THREAD_INIT_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
                self.thread_init_word_value(),
                retained_configuration.thread_init_word_value(),
            )));
        }
        if self.boot_program_start_word_value() != retained_configuration.boot_program_start_word_value() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory boot program start word at 0x{WII_BOOTSTRAP_BOOT_PROGRAM_START_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
                self.boot_program_start_word_value(),
                retained_configuration.boot_program_start_word_value(),
            )));
        }
        if self.bus_clock_word_value() != retained_configuration.bus_clock_word_value() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory bus clock word at 0x{WII_BOOTSTRAP_BUS_CLOCK_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
                self.bus_clock_word_value(),
                retained_configuration.bus_clock_word_value(),
            )));
        }
        if self.cpu_clock_word_value() != retained_configuration.cpu_clock_word_value() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory cpu clock word at 0x{WII_BOOTSTRAP_CPU_CLOCK_WORD_ADDRESS:08X} has 0x{:08X} but the retained typed configuration expects 0x{:08X}",
                self.cpu_clock_word_value(),
                retained_configuration.cpu_clock_word_value(),
            )));
        }
        if self.console_type_halfword_value() != retained_configuration.console_type_halfword_value() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory console type halfword at 0x{WII_BOOTSTRAP_CONSOLE_TYPE_HALFWORD_ADDRESS:08X} has 0x{:04X} but the retained typed configuration expects 0x{:04X}",
                self.console_type_halfword_value(),
                retained_configuration.console_type_halfword_value(),
            )));
        }
        if self.boot_program_version_halfword_value() != retained_configuration.boot_program_version_halfword_value() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory boot program version halfword at 0x{WII_BOOTSTRAP_BOOT_PROGRAM_VERSION_HALFWORD_ADDRESS:08X} has 0x{:04X} but the retained typed configuration expects 0x{:04X}",
                self.boot_program_version_halfword_value(),
                retained_configuration.boot_program_version_halfword_value(),
            )));
        }

        Ok(self)
    }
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
    use super::WiiBootstrapSystemConfiguration;

    #[test]
    fn builds_the_expected_configuration_for_an_e_region_disc() {
        let configuration = WiiBootstrapSystemConfiguration::from_disc_region_code('E');

        assert_eq!(configuration.booted_from_bootrom_magic_word_value(), 0x0D15_EA5E);
        assert_eq!(configuration.boot_flags_word_value(), 1);
        assert_eq!(configuration.mem1_size_bytes(), 0x0180_0000);
        assert_eq!(configuration.board_model_word_value(), 0x23);
        assert_eq!(configuration.arena_low_word_value(), 0);
        assert_eq!(configuration.tv_mode_word_value(), 1);
        assert_eq!(configuration.thread_init_word_value(), 0x8008_F7B8);
        assert_eq!(configuration.boot_program_start_word_value(), 0x8179_B500);
        assert_eq!(configuration.bus_clock_word_value(), 0x0E7B_E2C0);
        assert_eq!(configuration.cpu_clock_word_value(), 0x2B73_A840);
        assert_eq!(configuration.exi_word_0_value(), 0);
        assert_eq!(configuration.exi_word_1_value(), 0);
        assert_eq!(configuration.unknown_boot_word_value(), u32::MAX);
        assert_eq!(configuration.time_word_value(), 0);
        assert_eq!(configuration.apploader_state_word_value(), 0);
        assert_eq!(configuration.pad_init_halfword_value(), 0);
        assert_eq!(configuration.console_type_halfword_value(), 0x8201);
        assert_eq!(configuration.os_init_byte_value(), 0x80);
        assert_eq!(configuration.boot_program_version_halfword_value(), 0x0113);
    }

    #[test]
    fn builds_the_expected_configuration_for_a_non_e_region_disc() {
        let configuration = WiiBootstrapSystemConfiguration::from_disc_region_code('J');

        assert_eq!(configuration.tv_mode_word_value(), 0);
    }

    #[test]
    fn rejects_retained_tv_mode_drift() {
        let configuration_error = WiiBootstrapSystemConfiguration::new(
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
        )
        .validate_matches_retained_state(WiiBootstrapSystemConfiguration::new(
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
        ))
        .unwrap_err();

        assert_eq!(
            configuration_error.message(),
            "wii machine low-memory TV mode word at 0x800000CC has 0x00000000 but the retained typed configuration expects 0x00000001"
        );
    }

    #[test]
    fn reconstructs_a_typed_bootstrap_system_configuration_from_seeded_low_memory_values() {
        let configuration = WiiBootstrapSystemConfiguration::from_low_memory_values(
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
        let configuration_error = WiiBootstrapSystemConfiguration::from_low_memory_values(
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
        let configuration_error = WiiBootstrapSystemConfiguration::from_low_memory_values(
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
}
