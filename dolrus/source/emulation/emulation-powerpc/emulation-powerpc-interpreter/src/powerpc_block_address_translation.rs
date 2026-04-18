use common_errors::DolrusError;
use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

const POWERPC_CURRENT_MEM1_CACHED_BASE_ADDRESS: u32 = 0x8000_0000;
const POWERPC_CURRENT_MEM1_CACHED_END_ADDRESS: u32 = 0x8180_0000;

pub trait PowerPcBlockAddressTranslationExecutionState {
    fn block_address_translation_context(&self) -> &'static str;

    fn machine_state_register_value(&self) -> MachineStateRegister;

    fn bat_register_value(
        &self,
        bat_register_index: usize,
    ) -> Result<u32, DolrusError>;
}

pub fn translate_instruction_effective_address<ExecutionState>(
    execution_state: &ExecutionState,
    effective_address: u32,
) -> Result<u32, DolrusError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    translate_effective_address(execution_state, effective_address, PowerPcBlockAddressTranslationAccessKind::InstructionFetch)
}

pub fn translate_data_read_effective_address<ExecutionState>(
    execution_state: &ExecutionState,
    effective_address: u32,
) -> Result<u32, DolrusError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    translate_effective_address(execution_state, effective_address, PowerPcBlockAddressTranslationAccessKind::DataRead)
}

pub fn translate_data_write_effective_address<ExecutionState>(
    execution_state: &ExecutionState,
    effective_address: u32,
) -> Result<u32, DolrusError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    translate_effective_address(execution_state, effective_address, PowerPcBlockAddressTranslationAccessKind::DataWrite)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PowerPcBlockAddressTranslationAccessKind {
    InstructionFetch,
    DataRead,
    DataWrite,
}

impl PowerPcBlockAddressTranslationAccessKind {
    const fn bat_array_base_index(self) -> usize {
        match self {
            Self::InstructionFetch => 0,
            Self::DataRead | Self::DataWrite => 8,
        }
    }

    const fn relocated(
        self,
        machine_state_register: MachineStateRegister,
    ) -> bool {
        match self {
            Self::InstructionFetch => machine_state_register.instruction_relocation_enabled,
            Self::DataRead | Self::DataWrite => machine_state_register.data_relocation_enabled,
        }
    }

    const fn allows_protection_check(
        self,
        protection_bits: u32,
    ) -> bool {
        match self {
            Self::InstructionFetch | Self::DataRead => protection_bits != 0,
            Self::DataWrite => protection_bits == 0b10,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::InstructionFetch => "instruction fetch",
            Self::DataRead => "data read",
            Self::DataWrite => "data write",
        }
    }
}

fn translate_effective_address<ExecutionState>(
    execution_state: &ExecutionState,
    effective_address: u32,
    access_kind: PowerPcBlockAddressTranslationAccessKind,
) -> Result<u32, DolrusError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    let machine_state_register = execution_state.machine_state_register_value();
    if !access_kind.relocated(machine_state_register) {
        return Ok(effective_address);
    }

    for bat_pair_index in 0..4 {
        let upper_register_index = access_kind.bat_array_base_index() + (bat_pair_index * 2);
        let lower_register_index = upper_register_index + 1;
        let upper_register_value = execution_state.bat_register_value(upper_register_index)?;
        let lower_register_value = execution_state.bat_register_value(lower_register_index)?;

        if !bat_entry_is_valid_for_privilege(upper_register_value, machine_state_register.privilege_level) {
            continue;
        }

        let block_mask = decode_bat_block_compare_mask(execution_state, upper_register_index, upper_register_value)?;
        let effective_block_index = effective_address >> 17;
        let effective_base_block_index = decode_bat_upper_block_index(upper_register_value) & block_mask;
        if (effective_block_index & block_mask) != effective_base_block_index {
            continue;
        }

        let protection_bits = lower_register_value & 0b11;
        if !access_kind.allows_protection_check(protection_bits) {
            return Err(DolrusError::new(format!(
                "{} BAT entry {} denies {} at effective address 0x{effective_address:08X} with PP={protection_bits:02b}",
                execution_state.block_address_translation_context(),
                upper_register_index / 2,
                access_kind.label(),
            )));
        }

        let block_offset_mask = decode_bat_block_offset_mask(upper_register_value)?;
        let physical_base_address = (decode_bat_lower_block_index(lower_register_value) & block_mask) << 17;
        return Ok(physical_base_address | (effective_address & block_offset_mask));
    }

    if (POWERPC_CURRENT_MEM1_CACHED_BASE_ADDRESS..POWERPC_CURRENT_MEM1_CACHED_END_ADDRESS).contains(&effective_address) {
        return Ok(effective_address);
    }

    Err(DolrusError::new(format!(
        "{} does not yet implement page-table translation for {} effective address 0x{effective_address:08X} after BAT lookup",
        execution_state.block_address_translation_context(),
        access_kind.label(),
    )))
}

fn decode_bat_block_compare_mask<ExecutionState>(
    execution_state: &ExecutionState,
    bat_upper_register_index: usize,
    upper_register_value: u32,
) -> Result<u32, DolrusError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    let block_length_mask = decode_bat_block_length_mask(upper_register_value)?;
    let _ = execution_state;
    let _ = bat_upper_register_index;
    Ok((!block_length_mask) & 0x7FFF)
}

fn decode_bat_block_offset_mask(upper_register_value: u32) -> Result<u32, DolrusError> {
    let block_length_mask = decode_bat_block_length_mask(upper_register_value)?;
    let variable_block_bits = block_length_mask.count_ones();
    Ok((1u32 << (17 + variable_block_bits)) - 1)
}

fn decode_bat_block_length_mask(upper_register_value: u32) -> Result<u32, DolrusError> {
    let block_length_mask = (upper_register_value >> 2) & 0x07FF;
    if block_length_mask != 0 && (block_length_mask & (block_length_mask + 1)) != 0 {
        return Err(DolrusError::new(format!(
            "unsupported BAT block-length encoding 0b{block_length_mask:011b} in upper register value 0x{upper_register_value:08X}"
        )));
    }

    Ok(block_length_mask)
}

const fn decode_bat_upper_block_index(upper_register_value: u32) -> u32 {
    upper_register_value >> 17
}

const fn decode_bat_lower_block_index(lower_register_value: u32) -> u32 {
    lower_register_value >> 17
}

const fn bat_entry_is_valid_for_privilege(
    upper_register_value: u32,
    privilege_level: PowerPcPrivilegeLevel,
) -> bool {
    match privilege_level {
        PowerPcPrivilegeLevel::Supervisor => (upper_register_value & 0b10) != 0,
        PowerPcPrivilegeLevel::User => (upper_register_value & 0b1) != 0,
    }
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

    use super::{
        PowerPcBlockAddressTranslationExecutionState, translate_data_read_effective_address, translate_data_write_effective_address,
        translate_instruction_effective_address,
    };

    #[derive(Clone, Debug, Eq, PartialEq)]
    struct TestExecutionState {
        machine_state_register: MachineStateRegister,
        bat_registers: [u32; 16],
    }

    impl Default for TestExecutionState {
        fn default() -> Self {
            Self {
                machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
                bat_registers: [0; 16],
            }
        }
    }

    impl PowerPcBlockAddressTranslationExecutionState for TestExecutionState {
        fn block_address_translation_context(&self) -> &'static str {
            "test powerpc interpreter"
        }

        fn machine_state_register_value(&self) -> MachineStateRegister {
            self.machine_state_register
        }

        fn bat_register_value(
            &self,
            bat_register_index: usize,
        ) -> Result<u32, DolrusError> {
            self.bat_registers
                .get(bat_register_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("invalid BAT register index {bat_register_index}")))
        }
    }

    #[test]
    fn leaves_addresses_untranslated_when_relocation_is_disabled() {
        let execution_state = TestExecutionState::default();

        assert_eq!(translate_instruction_effective_address(&execution_state, 0x9000_3400).unwrap(), 0x9000_3400);
        assert_eq!(translate_data_read_effective_address(&execution_state, 0x9000_3200).unwrap(), 0x9000_3200);
        assert_eq!(translate_data_write_effective_address(&execution_state, 0x9000_3204).unwrap(), 0x9000_3204);
    }

    #[test]
    fn translates_instruction_and_data_effective_addresses_through_matching_bats() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, true),
            ..TestExecutionState::default()
        };
        execution_state.bat_registers[0] = bat_upper_register(0x9000_0000, 0, true, false);
        execution_state.bat_registers[1] = bat_lower_register(0x0000_0000, 0b10);
        execution_state.bat_registers[8] = bat_upper_register(0x9000_0000, 0, true, false);
        execution_state.bat_registers[9] = bat_lower_register(0x0000_0000, 0b10);

        assert_eq!(translate_instruction_effective_address(&execution_state, 0x9000_3400).unwrap(), 0x0000_3400);
        assert_eq!(translate_data_read_effective_address(&execution_state, 0x9000_3200).unwrap(), 0x0000_3200);
        assert_eq!(translate_data_write_effective_address(&execution_state, 0x9000_3204).unwrap(), 0x0000_3204);
    }

    #[test]
    fn matches_user_valid_bats_when_running_in_user_mode() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, false),
            ..TestExecutionState::default()
        };
        execution_state.bat_registers[0] = bat_upper_register(0x9000_0000, 0, false, true);
        execution_state.bat_registers[1] = bat_lower_register(0x0000_0000, 0b01);

        assert_eq!(translate_instruction_effective_address(&execution_state, 0x9000_1234).unwrap(), 0x0000_1234);
    }

    #[test]
    fn rejects_bat_block_encodings_that_are_not_contiguous_low_bits() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, false),
            ..TestExecutionState::default()
        };
        execution_state.bat_registers[0] = (0x9000_0000 & 0xFFFE_0000) | (0b000_0000_0101 << 2) | 0b10;
        execution_state.bat_registers[1] = bat_lower_register(0x0000_0000, 0b10);

        let translation_error = translate_instruction_effective_address(&execution_state, 0x9000_0100).unwrap_err();

        assert_eq!(
            translation_error.message(),
            "unsupported BAT block-length encoding 0b00000000101 in upper register value 0x90000016"
        );
    }

    #[test]
    fn rejects_protected_data_writes_after_a_bat_match() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, true),
            ..TestExecutionState::default()
        };
        execution_state.bat_registers[8] = bat_upper_register(0x9000_0000, 0, true, false);
        execution_state.bat_registers[9] = bat_lower_register(0x0000_0000, 0b01);

        let translation_error = translate_data_write_effective_address(&execution_state, 0x9000_3200).unwrap_err();

        assert_eq!(
            translation_error.message(),
            "test powerpc interpreter BAT entry 4 denies data write at effective address 0x90003200 with PP=01"
        );
    }

    #[test]
    fn reports_missing_page_translation_when_no_bat_matches_a_relocated_address() {
        let execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, false),
            ..TestExecutionState::default()
        };

        let translation_error = translate_instruction_effective_address(&execution_state, 0x9000_3400).unwrap_err();

        assert_eq!(
            translation_error.message(),
            "test powerpc interpreter does not yet implement page-table translation for instruction fetch effective address 0x90003400 after BAT lookup"
        );
    }

    #[test]
    fn preserves_the_existing_cached_mem1_window_when_relocation_is_enabled_without_a_matching_bat() {
        let execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, true),
            ..TestExecutionState::default()
        };

        assert_eq!(translate_instruction_effective_address(&execution_state, 0x8000_3400).unwrap(), 0x8000_3400);
        assert_eq!(translate_data_read_effective_address(&execution_state, 0x8000_3200).unwrap(), 0x8000_3200);
        assert_eq!(translate_data_write_effective_address(&execution_state, 0x8000_3204).unwrap(), 0x8000_3204);
    }

    const fn bat_upper_register(
        effective_base_address: u32,
        block_length_mask: u32,
        supervisor_valid: bool,
        user_valid: bool,
    ) -> u32 {
        (effective_base_address & 0xFFFE_0000) | (block_length_mask << 2) | ((supervisor_valid as u32) << 1) | (user_valid as u32)
    }

    const fn bat_lower_register(
        physical_base_address: u32,
        protection_bits: u32,
    ) -> u32 {
        (physical_base_address & 0xFFFE_0000) | protection_bits
    }
}
