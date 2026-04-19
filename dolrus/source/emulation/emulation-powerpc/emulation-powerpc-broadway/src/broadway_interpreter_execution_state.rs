use common_errors::DolrusError;
use emulation_powerpc_core::{MachineStateRegister, PowerPcFixedPointExceptionRegister};
use emulation_powerpc_interpreter::{
    PowerPcBlockAddressTranslationExecutionState, PowerPcConditionRegisterFieldMoveExecutionState, PowerPcConditionRegisterLogicalExecutionState,
    PowerPcConditionRegisterMoveExecutionState, PowerPcDecrementerExceptionExecutionState, PowerPcExceptionReturnExecutionState,
    PowerPcInstructionTimingExecutionState, PowerPcMachineStateRegisterMoveExecutionState, PowerPcProgramExceptionExecutionState,
    PowerPcSegmentRegisterMoveExecutionState, PowerPcSpecialPurposeRegisterMoveExecutionState, PowerPcStorageExceptionExecutionState,
    PowerPcSynchronizationExecutionState, PowerPcSystemCallExecutionState,
};

use crate::BroadwayExecutionState;

impl PowerPcConditionRegisterMoveExecutionState for BroadwayExecutionState {
    fn condition_register_value(&self) -> u32 {
        self.condition_register()
    }

    fn set_general_purpose_register_value(
        &mut self,
        register_index: usize,
        register_value: u32,
    ) -> Result<(), DolrusError> {
        self.set_general_purpose_register(register_index, register_value)
    }

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    ) {
        self.set_program_counter(program_counter);
    }
}

impl PowerPcBlockAddressTranslationExecutionState for BroadwayExecutionState {
    fn block_address_translation_context(&self) -> &'static str {
        "broadway interpreter"
    }

    fn machine_state_register_value(&self) -> MachineStateRegister {
        self.machine_state_register()
    }

    fn sdr1_value(&self) -> u32 {
        self.sdr1()
    }

    fn segment_register_value(
        &self,
        segment_register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.segment_register(segment_register_index)
    }

    fn bat_register_value(
        &self,
        bat_register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.bat_register(bat_register_index)
    }
}

impl PowerPcConditionRegisterFieldMoveExecutionState for BroadwayExecutionState {
    fn condition_register_field_value(
        &self,
        field_index: usize,
    ) -> Result<u8, DolrusError> {
        self.condition_register_field(field_index)
    }

    fn general_purpose_register_value(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.general_purpose_register(register_index)
    }

    fn set_condition_register_field_value(
        &mut self,
        field_index: usize,
        field_value: u8,
    ) -> Result<(), DolrusError> {
        self.set_condition_register_field(field_index, field_value)
    }

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    ) {
        self.set_program_counter(program_counter);
    }
}

impl PowerPcConditionRegisterLogicalExecutionState for BroadwayExecutionState {
    fn condition_register_bit_value(
        &self,
        bit_index: usize,
    ) -> Result<bool, DolrusError> {
        self.condition_register_bit(bit_index)
    }

    fn set_condition_register_bit_value(
        &mut self,
        bit_index: usize,
        bit_value: bool,
    ) -> Result<(), DolrusError> {
        self.set_condition_register_bit(bit_index, bit_value)
    }

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    ) {
        self.set_program_counter(program_counter);
    }
}

impl PowerPcSynchronizationExecutionState for BroadwayExecutionState {
    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    ) {
        self.set_program_counter(program_counter);
    }
}

impl PowerPcInstructionTimingExecutionState for BroadwayExecutionState {
    fn decrementer_value(&self) -> u32 {
        self.decrementer()
    }

    fn time_base_value(&self) -> u64 {
        self.time_base()
    }

    fn set_decrementer_value(
        &mut self,
        decrementer: u32,
    ) {
        self.set_decrementer(decrementer);
    }

    fn set_time_base_value(
        &mut self,
        time_base: u64,
    ) {
        self.set_time_base(time_base);
    }
}

impl PowerPcDecrementerExceptionExecutionState for BroadwayExecutionState {
    fn machine_state_register_value(&self) -> MachineStateRegister {
        self.machine_state_register()
    }

    fn pending_decrementer_exception_value(&self) -> bool {
        self.pending_decrementer_exception()
    }

    fn program_counter_value(&self) -> u32 {
        self.program_counter()
    }

    fn set_pending_decrementer_exception_value(
        &mut self,
        pending_decrementer_exception: bool,
    ) {
        self.set_pending_decrementer_exception(pending_decrementer_exception);
    }

    fn set_srr0_value(
        &mut self,
        srr0: u32,
    ) {
        self.set_srr0(srr0);
    }

    fn set_srr1_value(
        &mut self,
        srr1: u32,
    ) {
        self.set_srr1(srr1);
    }

    fn set_machine_state_register_value(
        &mut self,
        machine_state_register: MachineStateRegister,
    ) {
        self.set_machine_state_register(machine_state_register);
    }

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    ) {
        self.set_program_counter(program_counter);
    }
}

impl PowerPcProgramExceptionExecutionState for BroadwayExecutionState {
    fn machine_state_register_value(&self) -> MachineStateRegister {
        self.machine_state_register()
    }

    fn set_srr0_value(
        &mut self,
        srr0: u32,
    ) {
        self.set_srr0(srr0);
    }

    fn set_srr1_value(
        &mut self,
        srr1: u32,
    ) {
        self.set_srr1(srr1);
    }

    fn set_machine_state_register_value(
        &mut self,
        machine_state_register: MachineStateRegister,
    ) {
        self.set_machine_state_register(machine_state_register);
    }

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    ) {
        self.set_program_counter(program_counter);
    }
}

impl PowerPcSegmentRegisterMoveExecutionState for BroadwayExecutionState {
    fn segment_register_value(
        &self,
        segment_register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.segment_register(segment_register_index)
    }

    fn general_purpose_register_value(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.general_purpose_register(register_index)
    }

    fn set_segment_register_value(
        &mut self,
        segment_register_index: usize,
        segment_register_value: u32,
    ) -> Result<(), DolrusError> {
        self.set_segment_register(segment_register_index, segment_register_value)
    }

    fn set_general_purpose_register_value(
        &mut self,
        register_index: usize,
        register_value: u32,
    ) -> Result<(), DolrusError> {
        self.set_general_purpose_register(register_index, register_value)
    }
}

impl PowerPcSpecialPurposeRegisterMoveExecutionState for BroadwayExecutionState {
    fn special_purpose_register_move_context(&self) -> &'static str {
        "broadway interpreter"
    }

    fn fixed_point_exception_register_value(&self) -> PowerPcFixedPointExceptionRegister {
        self.fixed_point_exception_register()
    }

    fn count_register_value(&self) -> u32 {
        self.count_register()
    }

    fn data_storage_interrupt_status_register_value(&self) -> u32 {
        self.data_storage_interrupt_status_register()
    }

    fn data_address_register_value(&self) -> u32 {
        self.data_address_register()
    }

    fn decrementer_value(&self) -> u32 {
        self.decrementer()
    }

    fn link_register_value(&self) -> u32 {
        self.link_register()
    }

    fn bat_register_value(
        &self,
        bat_register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.bat_register(bat_register_index)
    }

    fn hid0_register_value(&self) -> u32 {
        self.hid0_register()
    }

    fn hid1_register_value(&self) -> u32 {
        self.hid1_register()
    }

    fn hid2_register_value(&self) -> u32 {
        self.hid2_register()
    }

    fn processor_version_register_value(&self) -> u32 {
        self.processor_version_register()
    }

    fn sdr1_value(&self) -> u32 {
        self.sdr1()
    }

    fn srr0_value(&self) -> u32 {
        self.srr0()
    }

    fn srr1_value(&self) -> u32 {
        self.srr1()
    }

    fn time_base_value(&self) -> u64 {
        self.time_base()
    }

    fn sprg_register_value(
        &self,
        sprg_register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.sprg_register(sprg_register_index)
    }

    fn general_purpose_register_value(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.general_purpose_register(register_index)
    }

    fn set_fixed_point_exception_register_value(
        &mut self,
        fixed_point_exception_register: PowerPcFixedPointExceptionRegister,
    ) {
        self.set_fixed_point_exception_register(fixed_point_exception_register);
    }

    fn set_count_register_value(
        &mut self,
        count_register: u32,
    ) {
        self.set_count_register(count_register);
    }

    fn set_data_storage_interrupt_status_register_value(
        &mut self,
        data_storage_interrupt_status_register: u32,
    ) {
        self.set_data_storage_interrupt_status_register(data_storage_interrupt_status_register);
    }

    fn set_data_address_register_value(
        &mut self,
        data_address_register: u32,
    ) {
        self.set_data_address_register(data_address_register);
    }

    fn set_decrementer_value(
        &mut self,
        decrementer: u32,
    ) {
        self.set_decrementer(decrementer);
    }

    fn pending_decrementer_exception_value(&self) -> bool {
        self.pending_decrementer_exception()
    }

    fn set_pending_decrementer_exception_value(
        &mut self,
        pending_decrementer_exception: bool,
    ) {
        self.set_pending_decrementer_exception(pending_decrementer_exception);
    }

    fn set_link_register_value(
        &mut self,
        link_register: u32,
    ) {
        self.set_link_register(link_register);
    }

    fn set_bat_register_value(
        &mut self,
        bat_register_index: usize,
        bat_register_value: u32,
    ) -> Result<(), DolrusError> {
        self.set_bat_register(bat_register_index, bat_register_value)
    }

    fn set_hid0_register_value(
        &mut self,
        hid0_register: u32,
    ) {
        self.set_hid0_register(hid0_register);
    }

    fn set_hid1_register_value(
        &mut self,
        hid1_register: u32,
    ) {
        self.set_hid1_register(hid1_register);
    }

    fn set_hid2_register_value(
        &mut self,
        hid2_register: u32,
    ) {
        self.set_hid2_register(hid2_register);
    }

    fn set_sdr1_value(
        &mut self,
        sdr1: u32,
    ) {
        self.set_sdr1(sdr1);
    }

    fn set_srr0_value(
        &mut self,
        srr0: u32,
    ) {
        self.set_srr0(srr0);
    }

    fn set_srr1_value(
        &mut self,
        srr1: u32,
    ) {
        self.set_srr1(srr1);
    }

    fn set_time_base_value(
        &mut self,
        time_base: u64,
    ) {
        self.set_time_base(time_base);
    }

    fn set_sprg_register_value(
        &mut self,
        sprg_register_index: usize,
        sprg_register_value: u32,
    ) -> Result<(), DolrusError> {
        self.set_sprg_register(sprg_register_index, sprg_register_value)
    }

    fn set_general_purpose_register_value(
        &mut self,
        register_index: usize,
        register_value: u32,
    ) -> Result<(), DolrusError> {
        self.set_general_purpose_register(register_index, register_value)
    }

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    ) {
        self.set_program_counter(program_counter);
    }
}

impl PowerPcMachineStateRegisterMoveExecutionState for BroadwayExecutionState {
    fn machine_state_register_value(&self) -> MachineStateRegister {
        self.machine_state_register()
    }

    fn general_purpose_register_value(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.general_purpose_register(register_index)
    }

    fn set_machine_state_register_value(
        &mut self,
        machine_state_register: MachineStateRegister,
    ) {
        self.set_machine_state_register(machine_state_register);
    }

    fn set_general_purpose_register_value(
        &mut self,
        register_index: usize,
        register_value: u32,
    ) -> Result<(), DolrusError> {
        self.set_general_purpose_register(register_index, register_value)
    }

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    ) {
        self.set_program_counter(program_counter);
    }
}

impl PowerPcStorageExceptionExecutionState for BroadwayExecutionState {
    fn machine_state_register_value(&self) -> MachineStateRegister {
        self.machine_state_register()
    }

    fn set_data_storage_interrupt_status_register_value(
        &mut self,
        data_storage_interrupt_status_register: u32,
    ) {
        self.set_data_storage_interrupt_status_register(data_storage_interrupt_status_register);
    }

    fn set_data_address_register_value(
        &mut self,
        data_address_register: u32,
    ) {
        self.set_data_address_register(data_address_register);
    }

    fn set_srr0_value(
        &mut self,
        srr0: u32,
    ) {
        self.set_srr0(srr0);
    }

    fn set_srr1_value(
        &mut self,
        srr1: u32,
    ) {
        self.set_srr1(srr1);
    }

    fn set_machine_state_register_value(
        &mut self,
        machine_state_register: MachineStateRegister,
    ) {
        self.set_machine_state_register(machine_state_register);
    }

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    ) {
        self.set_program_counter(program_counter);
    }
}

impl PowerPcExceptionReturnExecutionState for BroadwayExecutionState {
    fn machine_state_register_value(&self) -> MachineStateRegister {
        self.machine_state_register()
    }

    fn srr0_value(&self) -> u32 {
        self.srr0()
    }

    fn srr1_value(&self) -> u32 {
        self.srr1()
    }

    fn set_machine_state_register_value(
        &mut self,
        machine_state_register: MachineStateRegister,
    ) {
        self.set_machine_state_register(machine_state_register);
    }

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    ) {
        self.set_program_counter(program_counter);
    }
}

impl PowerPcSystemCallExecutionState for BroadwayExecutionState {
    fn machine_state_register_value(&self) -> MachineStateRegister {
        self.machine_state_register()
    }

    fn set_srr0_value(
        &mut self,
        srr0: u32,
    ) {
        self.set_srr0(srr0);
    }

    fn set_srr1_value(
        &mut self,
        srr1: u32,
    ) {
        self.set_srr1(srr1);
    }

    fn set_machine_state_register_value(
        &mut self,
        machine_state_register: MachineStateRegister,
    ) {
        self.set_machine_state_register(machine_state_register);
    }

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    ) {
        self.set_program_counter(program_counter);
    }
}
