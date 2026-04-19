use common_errors::DolrusError;
use emulation_powerpc_core::{PowerPcFixedPointExceptionRegister, PowerPcPrivilegeLevel};

use crate::{PowerPcProgramExceptionExecutionState, execute_privileged_instruction_program_exception};

pub const POWERPC_FIXED_POINT_EXCEPTION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 1;
pub const POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 8;
pub const POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 9;
pub const POWERPC_DATA_STORAGE_INTERRUPT_STATUS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 18;
pub const POWERPC_DATA_ADDRESS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 19;
pub const POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 22;
pub const POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 25;
pub const POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 528;
pub const POWERPC_INSTRUCTION_BAT0_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 529;
pub const POWERPC_INSTRUCTION_BAT1_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 530;
pub const POWERPC_INSTRUCTION_BAT1_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 531;
pub const POWERPC_INSTRUCTION_BAT2_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 532;
pub const POWERPC_INSTRUCTION_BAT2_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 533;
pub const POWERPC_INSTRUCTION_BAT3_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 534;
pub const POWERPC_INSTRUCTION_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 535;
pub const POWERPC_DATA_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 536;
pub const POWERPC_DATA_BAT0_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 537;
pub const POWERPC_DATA_BAT1_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 538;
pub const POWERPC_DATA_BAT1_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 539;
pub const POWERPC_DATA_BAT2_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 540;
pub const POWERPC_DATA_BAT2_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 541;
pub const POWERPC_DATA_BAT3_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 542;
pub const POWERPC_DATA_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 543;
pub const POWERPC_PROCESSOR_VERSION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 287;
pub const POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 272;
pub const POWERPC_SPRG1_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 273;
pub const POWERPC_SPRG2_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 274;
pub const POWERPC_SPRG3_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 275;
pub const POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 26;
pub const POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 27;
pub const POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 284;
pub const POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 285;
pub const POWERPC_HID2_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 920;
pub const POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 1008;
pub const POWERPC_HID1_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 1009;

pub trait PowerPcSpecialPurposeRegisterMoveExecutionState {
    fn special_purpose_register_move_context(&self) -> &'static str;

    fn fixed_point_exception_register_value(&self) -> PowerPcFixedPointExceptionRegister;

    fn count_register_value(&self) -> u32;

    fn data_storage_interrupt_status_register_value(&self) -> u32;

    fn data_address_register_value(&self) -> u32;

    fn decrementer_value(&self) -> u32;

    fn link_register_value(&self) -> u32;

    fn bat_register_value(
        &self,
        bat_register_index: usize,
    ) -> Result<u32, DolrusError>;

    fn hid0_register_value(&self) -> u32;

    fn hid1_register_value(&self) -> u32;

    fn hid2_register_value(&self) -> u32;

    fn processor_version_register_value(&self) -> u32;

    fn sdr1_value(&self) -> u32;

    fn srr0_value(&self) -> u32;

    fn srr1_value(&self) -> u32;

    fn time_base_value(&self) -> u64;

    fn sprg_register_value(
        &self,
        sprg_register_index: usize,
    ) -> Result<u32, DolrusError>;

    fn general_purpose_register_value(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError>;

    fn set_fixed_point_exception_register_value(
        &mut self,
        fixed_point_exception_register: PowerPcFixedPointExceptionRegister,
    );

    fn set_count_register_value(
        &mut self,
        count_register: u32,
    );

    fn set_data_storage_interrupt_status_register_value(
        &mut self,
        data_storage_interrupt_status_register: u32,
    );

    fn set_data_address_register_value(
        &mut self,
        data_address_register: u32,
    );

    fn set_decrementer_value(
        &mut self,
        decrementer: u32,
    );

    fn pending_decrementer_exception_value(&self) -> bool;

    fn set_pending_decrementer_exception_value(
        &mut self,
        pending_decrementer_exception: bool,
    );

    fn set_link_register_value(
        &mut self,
        link_register: u32,
    );

    fn set_bat_register_value(
        &mut self,
        bat_register_index: usize,
        bat_register_value: u32,
    ) -> Result<(), DolrusError>;

    fn set_hid0_register_value(
        &mut self,
        hid0_register: u32,
    );

    fn set_hid1_register_value(
        &mut self,
        hid1_register: u32,
    );

    fn set_hid2_register_value(
        &mut self,
        hid2_register: u32,
    );

    fn set_sdr1_value(
        &mut self,
        sdr1: u32,
    );

    fn set_srr0_value(
        &mut self,
        srr0: u32,
    );

    fn set_srr1_value(
        &mut self,
        srr1: u32,
    );

    fn set_time_base_value(
        &mut self,
        time_base: u64,
    );

    fn set_sprg_register_value(
        &mut self,
        sprg_register_index: usize,
        sprg_register_value: u32,
    ) -> Result<(), DolrusError>;

    fn set_general_purpose_register_value(
        &mut self,
        register_index: usize,
        register_value: u32,
    ) -> Result<(), DolrusError>;

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    );
}

pub fn execute_move_from_special_purpose_register<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    target_register_index: usize,
    special_purpose_register_index: u32,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcSpecialPurposeRegisterMoveExecutionState + PowerPcProgramExceptionExecutionState,
{
    if special_purpose_register_move_requires_supervisor_privilege(special_purpose_register_index)
        && execution_state.machine_state_register_value().privilege_level == PowerPcPrivilegeLevel::User
    {
        execute_privileged_instruction_program_exception(execution_state, current_instruction_address);
        return Ok(());
    }

    let special_purpose_register_value = match special_purpose_register_index {
        POWERPC_FIXED_POINT_EXCEPTION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state
            .fixed_point_exception_register_value()
            .to_powerpc_bits(),
        POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.count_register_value(),
        POWERPC_DATA_STORAGE_INTERRUPT_STATUS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.data_storage_interrupt_status_register_value(),
        POWERPC_DATA_ADDRESS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.data_address_register_value(),
        POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.decrementer_value(),
        POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.link_register_value(),
        POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX..=POWERPC_DATA_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.bat_register_value((special_purpose_register_index - POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX) as usize)?
        }
        POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.hid0_register_value(),
        POWERPC_HID1_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.hid1_register_value(),
        POWERPC_HID2_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.hid2_register_value(),
        POWERPC_PROCESSOR_VERSION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.processor_version_register_value(),
        POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.sdr1_value(),
        POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX..=POWERPC_SPRG3_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.sprg_register_value((special_purpose_register_index - POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX) as usize)?
        }
        POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.srr0_value(),
        POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.srr1_value(),
        POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.time_base_value() as u32,
        POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX => (execution_state.time_base_value() >> 32) as u32,
        _ => {
            return Err(unsupported_special_purpose_register_move_error(
                execution_state.special_purpose_register_move_context(),
                instruction_word,
                current_instruction_address,
            ));
        }
    };

    execution_state.set_general_purpose_register_value(target_register_index, special_purpose_register_value)?;
    PowerPcSpecialPurposeRegisterMoveExecutionState::set_program_counter_value(execution_state, current_instruction_address.wrapping_add(4));
    Ok(())
}

pub fn execute_move_to_special_purpose_register<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    source_register_index: usize,
    special_purpose_register_index: u32,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcSpecialPurposeRegisterMoveExecutionState + PowerPcProgramExceptionExecutionState,
{
    if special_purpose_register_move_requires_supervisor_privilege(special_purpose_register_index)
        && execution_state.machine_state_register_value().privilege_level == PowerPcPrivilegeLevel::User
    {
        execute_privileged_instruction_program_exception(execution_state, current_instruction_address);
        return Ok(());
    }

    let source_register_value = execution_state.general_purpose_register_value(source_register_index)?;
    match special_purpose_register_index {
        POWERPC_FIXED_POINT_EXCEPTION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_fixed_point_exception_register_value(PowerPcFixedPointExceptionRegister::from_powerpc_bits(source_register_value));
        }
        POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.set_count_register_value(source_register_value),
        POWERPC_DATA_STORAGE_INTERRUPT_STATUS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_data_storage_interrupt_status_register_value(source_register_value);
        }
        POWERPC_DATA_ADDRESS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_data_address_register_value(source_register_value);
        }
        POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX => {
            write_powerpc_decrementer_value(execution_state, source_register_value);
        }
        POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.set_link_register_value(source_register_value),
        POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX..=POWERPC_DATA_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_bat_register_value(
                (special_purpose_register_index - POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX) as usize,
                source_register_value,
            )?;
        }
        POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_hid0_register_value(write_powerpc_hid0_value(source_register_value));
        }
        POWERPC_HID1_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_hid1_register_value(write_powerpc_hid1_value(source_register_value));
        }
        POWERPC_HID2_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_hid2_register_value(write_powerpc_hid2_value(execution_state.hid2_register_value(), source_register_value));
        }
        POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_sdr1_value(source_register_value);
        }
        POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX..=POWERPC_SPRG3_SPECIAL_PURPOSE_REGISTER_INDEX => {
            execution_state.set_sprg_register_value(
                (special_purpose_register_index - POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX) as usize,
                source_register_value,
            )?;
        }
        POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX => {
            PowerPcSpecialPurposeRegisterMoveExecutionState::set_srr0_value(execution_state, source_register_value);
        }
        POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX => {
            PowerPcSpecialPurposeRegisterMoveExecutionState::set_srr1_value(execution_state, source_register_value);
        }
        POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX => {
            let next_time_base = (execution_state.time_base_value() & 0xFFFF_FFFF_0000_0000) | u64::from(source_register_value);
            execution_state.set_time_base_value(next_time_base);
        }
        POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX => {
            let next_time_base = (u64::from(source_register_value) << 32) | (execution_state.time_base_value() & 0x0000_0000_FFFF_FFFF);
            execution_state.set_time_base_value(next_time_base);
        }
        _ => {
            return Err(unsupported_special_purpose_register_move_error(
                execution_state.special_purpose_register_move_context(),
                instruction_word,
                current_instruction_address,
            ));
        }
    }

    PowerPcSpecialPurposeRegisterMoveExecutionState::set_program_counter_value(execution_state, current_instruction_address.wrapping_add(4));
    Ok(())
}

fn unsupported_special_purpose_register_move_error(
    execution_context: &str,
    instruction_word: u32,
    current_instruction_address: u32,
) -> DolrusError {
    DolrusError::new(format!(
        "{execution_context} only supports fixed-point exception register, count-register, DAR, DSISR, decrementer, link-register, IBAT0-3/DBAT0-3, HID0/HID1/HID2, PVR, SDR1, SPRG0-3, SRR0/SRR1, and TBL/TBU special-purpose register moves today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
    ))
}

fn special_purpose_register_move_requires_supervisor_privilege(special_purpose_register_index: u32) -> bool {
    matches!(
        special_purpose_register_index,
        POWERPC_DATA_STORAGE_INTERRUPT_STATUS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_DATA_ADDRESS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_INSTRUCTION_BAT0_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_INSTRUCTION_BAT1_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_INSTRUCTION_BAT1_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_INSTRUCTION_BAT2_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_INSTRUCTION_BAT2_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_INSTRUCTION_BAT3_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_INSTRUCTION_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_DATA_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_DATA_BAT0_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_DATA_BAT1_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_DATA_BAT1_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_DATA_BAT2_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_DATA_BAT2_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_DATA_BAT3_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_DATA_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_HID1_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_HID2_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_PROCESSOR_VERSION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_SPRG0_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_SPRG1_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_SPRG2_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_SPRG3_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_SRR0_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_SRR1_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_TIME_BASE_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX
            | POWERPC_TIME_BASE_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX
    )
}

fn write_powerpc_decrementer_value<ExecutionState>(
    execution_state: &mut ExecutionState,
    decrementer: u32,
) where
    ExecutionState: PowerPcSpecialPurposeRegisterMoveExecutionState,
{
    let previous_decrementer = execution_state.decrementer_value();
    execution_state.set_decrementer_value(decrementer);

    let next_decrementer_is_negative = powerpc_decrementer_negative_bit_is_set(decrementer);
    if !next_decrementer_is_negative {
        execution_state.set_pending_decrementer_exception_value(false);
        return;
    }

    let previous_decrementer_was_negative = powerpc_decrementer_negative_bit_is_set(previous_decrementer);
    if !previous_decrementer_was_negative {
        execution_state.set_pending_decrementer_exception_value(true);
    }
}

const fn powerpc_decrementer_negative_bit_is_set(decrementer: u32) -> bool {
    (decrementer & 0x8000_0000) != 0
}

const fn write_powerpc_hid0_value(hid0_register: u32) -> u32 {
    hid0_register & !(1 << 11)
}

const fn write_powerpc_hid1_value(hid1_register: u32) -> u32 {
    hid1_register & 0xF800_0000
}

const fn write_powerpc_hid2_value(
    previous_hid2_register: u32,
    hid2_register: u32,
) -> u32 {
    (hid2_register & 0xF0FF_0000) | (previous_hid2_register & 0x0F00_0000)
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_powerpc_core::{MachineStateRegister, PowerPcFixedPointExceptionRegister, PowerPcPrivilegeLevel};

    use super::{
        POWERPC_DATA_ADDRESS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_DATA_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX,
        POWERPC_DATA_STORAGE_INTERRUPT_STATUS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX,
        POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_HID1_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_HID2_SPECIAL_PURPOSE_REGISTER_INDEX,
        POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_PROCESSOR_VERSION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX,
        POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX, PowerPcSpecialPurposeRegisterMoveExecutionState, execute_move_from_special_purpose_register,
        execute_move_to_special_purpose_register,
    };
    use crate::PowerPcProgramExceptionExecutionState;

    #[derive(Clone, Debug, Eq, PartialEq)]
    struct TestExecutionState {
        machine_state_register: MachineStateRegister,
        fixed_point_exception_register: PowerPcFixedPointExceptionRegister,
        general_purpose_registers: [u32; 32],
        data_storage_interrupt_status_register: u32,
        data_address_register: u32,
        decrementer: u32,
        pending_decrementer_exception: bool,
        count_register: u32,
        link_register: u32,
        bat_registers: [u32; 16],
        hid0_register: u32,
        hid1_register: u32,
        hid2_register: u32,
        processor_version_register: u32,
        sdr1: u32,
        srr0: u32,
        srr1: u32,
        time_base: u64,
        sprg_registers: [u32; 4],
        program_counter: u32,
    }

    impl Default for TestExecutionState {
        fn default() -> Self {
            Self {
                machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
                fixed_point_exception_register: PowerPcFixedPointExceptionRegister::new(false, false, false, 0),
                general_purpose_registers: [0; 32],
                data_storage_interrupt_status_register: 0,
                data_address_register: 0,
                decrementer: 0,
                pending_decrementer_exception: false,
                count_register: 0,
                link_register: 0,
                bat_registers: [0; 16],
                hid0_register: 0x0011_C664,
                hid1_register: 0x8000_0000,
                hid2_register: 0xE000_0000,
                processor_version_register: 0x0008_7000,
                sdr1: 0,
                srr0: 0,
                srr1: 0,
                time_base: 0,
                sprg_registers: [0; 4],
                program_counter: 0x8000_3100,
            }
        }
    }

    impl PowerPcProgramExceptionExecutionState for TestExecutionState {
        fn machine_state_register_value(&self) -> MachineStateRegister {
            self.machine_state_register
        }

        fn set_srr0_value(
            &mut self,
            srr0: u32,
        ) {
            self.srr0 = srr0;
        }

        fn set_srr1_value(
            &mut self,
            srr1: u32,
        ) {
            self.srr1 = srr1;
        }

        fn set_machine_state_register_value(
            &mut self,
            machine_state_register: MachineStateRegister,
        ) {
            self.machine_state_register = machine_state_register;
        }

        fn set_program_counter_value(
            &mut self,
            program_counter: u32,
        ) {
            self.program_counter = program_counter;
        }
    }

    impl PowerPcSpecialPurposeRegisterMoveExecutionState for TestExecutionState {
        fn special_purpose_register_move_context(&self) -> &'static str {
            "test interpreter"
        }

        fn fixed_point_exception_register_value(&self) -> PowerPcFixedPointExceptionRegister {
            self.fixed_point_exception_register
        }

        fn count_register_value(&self) -> u32 {
            self.count_register
        }

        fn data_storage_interrupt_status_register_value(&self) -> u32 {
            self.data_storage_interrupt_status_register
        }

        fn data_address_register_value(&self) -> u32 {
            self.data_address_register
        }

        fn decrementer_value(&self) -> u32 {
            self.decrementer
        }

        fn link_register_value(&self) -> u32 {
            self.link_register
        }

        fn bat_register_value(
            &self,
            bat_register_index: usize,
        ) -> Result<u32, DolrusError> {
            self.bat_registers
                .get(bat_register_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("invalid block address translation register index {bat_register_index}")))
        }

        fn hid0_register_value(&self) -> u32 {
            self.hid0_register
        }

        fn hid1_register_value(&self) -> u32 {
            self.hid1_register
        }

        fn hid2_register_value(&self) -> u32 {
            self.hid2_register
        }

        fn processor_version_register_value(&self) -> u32 {
            self.processor_version_register
        }

        fn sdr1_value(&self) -> u32 {
            self.sdr1
        }

        fn srr0_value(&self) -> u32 {
            self.srr0
        }

        fn srr1_value(&self) -> u32 {
            self.srr1
        }

        fn time_base_value(&self) -> u64 {
            self.time_base
        }

        fn sprg_register_value(
            &self,
            sprg_register_index: usize,
        ) -> Result<u32, DolrusError> {
            self.sprg_registers
                .get(sprg_register_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("invalid sprg register index {sprg_register_index}")))
        }

        fn general_purpose_register_value(
            &self,
            register_index: usize,
        ) -> Result<u32, DolrusError> {
            self.general_purpose_registers
                .get(register_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("invalid general-purpose register index {register_index}")))
        }

        fn set_fixed_point_exception_register_value(
            &mut self,
            fixed_point_exception_register: PowerPcFixedPointExceptionRegister,
        ) {
            self.fixed_point_exception_register = fixed_point_exception_register;
        }

        fn set_count_register_value(
            &mut self,
            count_register: u32,
        ) {
            self.count_register = count_register;
        }

        fn set_data_storage_interrupt_status_register_value(
            &mut self,
            data_storage_interrupt_status_register: u32,
        ) {
            self.data_storage_interrupt_status_register = data_storage_interrupt_status_register;
        }

        fn set_data_address_register_value(
            &mut self,
            data_address_register: u32,
        ) {
            self.data_address_register = data_address_register;
        }

        fn set_decrementer_value(
            &mut self,
            decrementer: u32,
        ) {
            self.decrementer = decrementer;
        }

        fn pending_decrementer_exception_value(&self) -> bool {
            self.pending_decrementer_exception
        }

        fn set_pending_decrementer_exception_value(
            &mut self,
            pending_decrementer_exception: bool,
        ) {
            self.pending_decrementer_exception = pending_decrementer_exception;
        }

        fn set_link_register_value(
            &mut self,
            link_register: u32,
        ) {
            self.link_register = link_register;
        }

        fn set_bat_register_value(
            &mut self,
            bat_register_index: usize,
            bat_register_value: u32,
        ) -> Result<(), DolrusError> {
            let destination_register = self
                .bat_registers
                .get_mut(bat_register_index)
                .ok_or_else(|| DolrusError::new(format!("invalid block address translation register index {bat_register_index}")))?;
            *destination_register = bat_register_value;
            Ok(())
        }

        fn set_hid0_register_value(
            &mut self,
            hid0_register: u32,
        ) {
            self.hid0_register = hid0_register;
        }

        fn set_hid1_register_value(
            &mut self,
            hid1_register: u32,
        ) {
            self.hid1_register = hid1_register;
        }

        fn set_hid2_register_value(
            &mut self,
            hid2_register: u32,
        ) {
            self.hid2_register = hid2_register;
        }

        fn set_sdr1_value(
            &mut self,
            sdr1: u32,
        ) {
            self.sdr1 = sdr1;
        }

        fn set_srr0_value(
            &mut self,
            srr0: u32,
        ) {
            self.srr0 = srr0;
        }

        fn set_srr1_value(
            &mut self,
            srr1: u32,
        ) {
            self.srr1 = srr1;
        }

        fn set_time_base_value(
            &mut self,
            time_base: u64,
        ) {
            self.time_base = time_base;
        }

        fn set_sprg_register_value(
            &mut self,
            sprg_register_index: usize,
            sprg_register_value: u32,
        ) -> Result<(), DolrusError> {
            let destination_register = self
                .sprg_registers
                .get_mut(sprg_register_index)
                .ok_or_else(|| DolrusError::new(format!("invalid sprg register index {sprg_register_index}")))?;
            *destination_register = sprg_register_value;
            Ok(())
        }

        fn set_general_purpose_register_value(
            &mut self,
            register_index: usize,
            register_value: u32,
        ) -> Result<(), DolrusError> {
            let destination_register = self
                .general_purpose_registers
                .get_mut(register_index)
                .ok_or_else(|| DolrusError::new(format!("invalid general-purpose register index {register_index}")))?;
            *destination_register = register_value;
            Ok(())
        }

        fn set_program_counter_value(
            &mut self,
            program_counter: u32,
        ) {
            self.program_counter = program_counter;
        }
    }

    #[test]
    fn move_to_decrementer_latches_a_pending_exception_when_mtdec_sets_the_negative_bit() {
        let mut execution_state = TestExecutionState {
            decrementer: 0x0000_0004,
            ..TestExecutionState::default()
        };
        execution_state.general_purpose_registers[4] = 0x8000_0010;

        execute_move_to_special_purpose_register(
            &mut execution_state,
            0x8000_3100,
            0x7C8003A6,
            4,
            POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX,
        )
        .unwrap();

        assert_eq!(execution_state.decrementer, 0x8000_0010);
        assert!(execution_state.pending_decrementer_exception);
        assert_eq!(execution_state.program_counter, 0x8000_3104);
    }

    #[test]
    fn move_from_processor_version_register_reads_the_modeled_cpu_identifier() {
        let mut execution_state = TestExecutionState {
            processor_version_register: 0x0008_3214,
            ..TestExecutionState::default()
        };

        execute_move_from_special_purpose_register(
            &mut execution_state,
            0x8000_3100,
            0x7D8302A6,
            12,
            POWERPC_PROCESSOR_VERSION_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX,
        )
        .unwrap();

        assert_eq!(execution_state.general_purpose_registers[12], 0x0008_3214);
        assert_eq!(execution_state.program_counter, 0x8000_3104);
    }

    #[test]
    fn move_from_and_to_hid_registers_use_the_modeled_defaults_and_write_masks() {
        let mut execution_state = TestExecutionState {
            hid0_register: 0x0011_C664,
            hid1_register: 0x8000_0000,
            hid2_register: 0xEA55_0000,
            ..TestExecutionState::default()
        };
        execution_state.general_purpose_registers[4] = 0xFFFF_FFFF;
        execution_state.general_purpose_registers[5] = 0x1234_5678;
        execution_state.general_purpose_registers[6] = 0xABCD_0000;

        execute_move_from_special_purpose_register(&mut execution_state, 0x8000_3100, 0x7D9002A6, 12, POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX).unwrap();
        execute_move_from_special_purpose_register(&mut execution_state, 0x8000_3104, 0x7DB102A6, 13, POWERPC_HID1_SPECIAL_PURPOSE_REGISTER_INDEX).unwrap();
        execute_move_from_special_purpose_register(&mut execution_state, 0x8000_3108, 0x7DD902A6, 14, POWERPC_HID2_SPECIAL_PURPOSE_REGISTER_INDEX).unwrap();
        execute_move_to_special_purpose_register(&mut execution_state, 0x8000_310C, 0x7C80FBA6, 4, POWERPC_HID0_SPECIAL_PURPOSE_REGISTER_INDEX).unwrap();
        execute_move_to_special_purpose_register(&mut execution_state, 0x8000_3110, 0x7CA1FBA6, 5, POWERPC_HID1_SPECIAL_PURPOSE_REGISTER_INDEX).unwrap();
        execute_move_to_special_purpose_register(&mut execution_state, 0x8000_3114, 0x7CC1FBA6, 6, POWERPC_HID2_SPECIAL_PURPOSE_REGISTER_INDEX).unwrap();

        assert_eq!(execution_state.general_purpose_registers[12], 0x0011_C664);
        assert_eq!(execution_state.general_purpose_registers[13], 0x8000_0000);
        assert_eq!(execution_state.general_purpose_registers[14], 0xEA55_0000);
        assert_eq!(execution_state.hid0_register, 0xFFFF_F7FF);
        assert_eq!(execution_state.hid1_register, 0x1000_0000);
        assert_eq!(execution_state.hid2_register, 0xAACD_0000);
        assert_eq!(execution_state.program_counter, 0x8000_3118);
    }

    #[test]
    fn move_from_and_to_block_address_translation_registers_use_modeled_storage() {
        let mut execution_state = TestExecutionState::default();
        execution_state.bat_registers[0] = 0x8123_1FFE;
        execution_state.bat_registers[15] = 0x0123_0002;
        execution_state.general_purpose_registers[4] = 0x9000_1FFE;
        execution_state.general_purpose_registers[5] = 0x1000_0002;

        execute_move_from_special_purpose_register(
            &mut execution_state,
            0x8000_3100,
            0x7D9002A6,
            12,
            POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX,
        )
        .unwrap();
        execute_move_from_special_purpose_register(
            &mut execution_state,
            0x8000_3104,
            0x7DBF02A6,
            13,
            POWERPC_DATA_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX,
        )
        .unwrap();
        execute_move_to_special_purpose_register(
            &mut execution_state,
            0x8000_3108,
            0x7C80FBA6,
            4,
            POWERPC_INSTRUCTION_BAT0_UPPER_SPECIAL_PURPOSE_REGISTER_INDEX,
        )
        .unwrap();
        execute_move_to_special_purpose_register(
            &mut execution_state,
            0x8000_310C,
            0x7CA1FBA6,
            5,
            POWERPC_DATA_BAT3_LOWER_SPECIAL_PURPOSE_REGISTER_INDEX,
        )
        .unwrap();

        assert_eq!(execution_state.general_purpose_registers[12], 0x8123_1FFE);
        assert_eq!(execution_state.general_purpose_registers[13], 0x0123_0002);
        assert_eq!(execution_state.bat_registers[0], 0x9000_1FFE);
        assert_eq!(execution_state.bat_registers[15], 0x1000_0002);
        assert_eq!(execution_state.program_counter, 0x8000_3110);
    }

    #[test]
    fn move_from_and_to_sdr1_uses_modeled_storage() {
        let mut execution_state = TestExecutionState {
            sdr1: 0x1234_0000,
            ..TestExecutionState::default()
        };
        execution_state.general_purpose_registers[4] = 0x5678_0000;

        execute_move_from_special_purpose_register(&mut execution_state, 0x8000_3100, 0x7D9902A6, 12, POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX).unwrap();
        execute_move_to_special_purpose_register(&mut execution_state, 0x8000_3104, 0x7C99FBA6, 4, POWERPC_SDR1_SPECIAL_PURPOSE_REGISTER_INDEX).unwrap();

        assert_eq!(execution_state.general_purpose_registers[12], 0x1234_0000);
        assert_eq!(execution_state.sdr1, 0x5678_0000);
        assert_eq!(execution_state.program_counter, 0x8000_3108);
    }

    #[test]
    fn move_from_and_to_dar_and_dsisr_use_modeled_storage() {
        let mut execution_state = TestExecutionState {
            data_storage_interrupt_status_register: 0x4200_0000,
            data_address_register: 0x9000_3200,
            ..TestExecutionState::default()
        };
        execution_state.general_purpose_registers[4] = 0x0200_0000;
        execution_state.general_purpose_registers[5] = 0x8000_1234;

        execute_move_from_special_purpose_register(
            &mut execution_state,
            0x8000_3100,
            0x7D9902A6,
            12,
            POWERPC_DATA_STORAGE_INTERRUPT_STATUS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX,
        )
        .unwrap();
        execute_move_from_special_purpose_register(
            &mut execution_state,
            0x8000_3104,
            0x7DB902A6,
            13,
            POWERPC_DATA_ADDRESS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX,
        )
        .unwrap();
        execute_move_to_special_purpose_register(
            &mut execution_state,
            0x8000_3108,
            0x7C99FBA6,
            4,
            POWERPC_DATA_STORAGE_INTERRUPT_STATUS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX,
        )
        .unwrap();
        execute_move_to_special_purpose_register(
            &mut execution_state,
            0x8000_310C,
            0x7CB9FBA6,
            5,
            POWERPC_DATA_ADDRESS_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX,
        )
        .unwrap();

        assert_eq!(execution_state.general_purpose_registers[12], 0x4200_0000);
        assert_eq!(execution_state.general_purpose_registers[13], 0x9000_3200);
        assert_eq!(execution_state.data_storage_interrupt_status_register, 0x0200_0000);
        assert_eq!(execution_state.data_address_register, 0x8000_1234);
        assert_eq!(execution_state.program_counter, 0x8000_3110);
    }

    #[test]
    fn move_to_decrementer_clears_a_latched_pending_exception_when_mtdec_sets_a_nonnegative_value() {
        let mut execution_state = TestExecutionState {
            decrementer: 0xFFFF_FFFC,
            pending_decrementer_exception: true,
            ..TestExecutionState::default()
        };
        execution_state.general_purpose_registers[4] = 0x0000_0010;

        execute_move_to_special_purpose_register(
            &mut execution_state,
            0x8000_3100,
            0x7C8003A6,
            4,
            POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX,
        )
        .unwrap();

        assert_eq!(execution_state.decrementer, 0x0000_0010);
        assert!(!execution_state.pending_decrementer_exception);
        assert_eq!(execution_state.program_counter, 0x8000_3104);
    }

    #[test]
    fn move_to_decrementer_does_not_relatch_when_mtdec_keeps_the_decrementer_negative() {
        let mut execution_state = TestExecutionState {
            decrementer: 0xFFFF_FFFC,
            pending_decrementer_exception: false,
            ..TestExecutionState::default()
        };
        execution_state.general_purpose_registers[4] = 0x8000_0010;

        execute_move_to_special_purpose_register(
            &mut execution_state,
            0x8000_3100,
            0x7C8003A6,
            4,
            POWERPC_DECREMENTER_SPECIAL_PURPOSE_REGISTER_INDEX,
        )
        .unwrap();

        assert_eq!(execution_state.decrementer, 0x8000_0010);
        assert!(!execution_state.pending_decrementer_exception);
        assert_eq!(execution_state.program_counter, 0x8000_3104);
    }
}
