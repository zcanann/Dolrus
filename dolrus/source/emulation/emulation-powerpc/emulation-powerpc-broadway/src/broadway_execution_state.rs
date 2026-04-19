use common_errors::DolrusError;
use emulation_powerpc_core::{MachineStateRegister, PowerPcConditionRegister, PowerPcFixedPointExceptionRegister};

use crate::BroadwayLaunchState;
use crate::broadway_model::{BROADWAY_HID0_REGISTER, BROADWAY_HID1_REGISTER, BROADWAY_HID2_REGISTER, BROADWAY_PROCESSOR_VERSION_REGISTER};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BroadwayExecutionState {
    machine_state_register: MachineStateRegister,
    general_purpose_registers: [u32; 32],
    condition_register: PowerPcConditionRegister,
    fixed_point_exception_register: PowerPcFixedPointExceptionRegister,
    count_register: u32,
    data_storage_interrupt_status_register: u32,
    data_address_register: u32,
    decrementer: u32,
    pending_decrementer_exception: bool,
    link_register: u32,
    bat_registers: [u32; 16],
    hid0_register: u32,
    hid1_register: u32,
    hid2_register: u32,
    processor_version_register: u32,
    sdr1: u32,
    segment_registers: [u32; 16],
    sprg_registers: [u32; 4],
    srr0: u32,
    srr1: u32,
    time_base: u64,
    program_counter: u32,
}

impl BroadwayExecutionState {
    pub const fn new(
        machine_state_register: MachineStateRegister,
        general_purpose_registers: [u32; 32],
        link_register: u32,
        program_counter: u32,
    ) -> Self {
        Self {
            machine_state_register,
            general_purpose_registers,
            condition_register: PowerPcConditionRegister::new(),
            fixed_point_exception_register: PowerPcFixedPointExceptionRegister::new(false, false, false, 0),
            count_register: 0,
            data_storage_interrupt_status_register: 0,
            data_address_register: 0,
            decrementer: 0,
            pending_decrementer_exception: false,
            link_register,
            bat_registers: [0; 16],
            hid0_register: BROADWAY_HID0_REGISTER,
            hid1_register: BROADWAY_HID1_REGISTER,
            hid2_register: BROADWAY_HID2_REGISTER,
            processor_version_register: BROADWAY_PROCESSOR_VERSION_REGISTER,
            sdr1: 0,
            segment_registers: [0; 16],
            sprg_registers: [0; 4],
            srr0: 0,
            srr1: 0,
            time_base: 0,
            program_counter,
        }
    }

    pub const fn machine_state_register(&self) -> MachineStateRegister {
        self.machine_state_register
    }

    pub fn set_machine_state_register(
        &mut self,
        machine_state_register: MachineStateRegister,
    ) {
        self.machine_state_register = machine_state_register;
    }

    pub const fn general_purpose_registers(&self) -> &[u32; 32] {
        &self.general_purpose_registers
    }

    pub const fn condition_register(&self) -> u32 {
        self.condition_register.value()
    }

    pub fn general_purpose_register(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.general_purpose_registers
            .get(register_index)
            .copied()
            .ok_or_else(|| DolrusError::new(format!("broadway execution state register index {register_index} is out of range")))
    }

    pub fn set_general_purpose_register(
        &mut self,
        register_index: usize,
        register_value: u32,
    ) -> Result<(), DolrusError> {
        let register = self
            .general_purpose_registers
            .get_mut(register_index)
            .ok_or_else(|| DolrusError::new(format!("broadway execution state register index {register_index} is out of range")))?;
        *register = register_value;
        Ok(())
    }

    pub fn set_condition_register(
        &mut self,
        condition_register: u32,
    ) {
        self.condition_register.set_value(condition_register);
    }

    pub fn condition_register_bit(
        &self,
        bit_index: usize,
    ) -> Result<bool, DolrusError> {
        self.condition_register.bit(bit_index)
    }

    pub fn set_condition_register_bit(
        &mut self,
        bit_index: usize,
        bit_value: bool,
    ) -> Result<(), DolrusError> {
        self.condition_register.set_bit(bit_index, bit_value)
    }

    pub fn condition_register_field(
        &self,
        field_index: usize,
    ) -> Result<u8, DolrusError> {
        self.condition_register.field(field_index)
    }

    pub fn set_condition_register_field(
        &mut self,
        field_index: usize,
        field_value: u8,
    ) -> Result<(), DolrusError> {
        self.condition_register.set_field(field_index, field_value)
    }

    pub const fn link_register(&self) -> u32 {
        self.link_register
    }

    pub fn bat_register(
        &self,
        bat_register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.bat_registers
            .get(bat_register_index)
            .copied()
            .ok_or_else(|| DolrusError::new(format!("broadway execution state BAT register index {bat_register_index} is out of range")))
    }

    pub const fn hid0_register(&self) -> u32 {
        self.hid0_register
    }

    pub const fn hid1_register(&self) -> u32 {
        self.hid1_register
    }

    pub const fn hid2_register(&self) -> u32 {
        self.hid2_register
    }

    pub const fn processor_version_register(&self) -> u32 {
        self.processor_version_register
    }

    pub const fn sdr1(&self) -> u32 {
        self.sdr1
    }

    pub fn segment_register(
        &self,
        segment_register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.segment_registers
            .get(segment_register_index)
            .copied()
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "broadway execution state segment register index {segment_register_index} is out of range"
                ))
            })
    }

    pub const fn count_register(&self) -> u32 {
        self.count_register
    }

    pub const fn data_storage_interrupt_status_register(&self) -> u32 {
        self.data_storage_interrupt_status_register
    }

    pub const fn data_address_register(&self) -> u32 {
        self.data_address_register
    }

    pub const fn fixed_point_exception_register(&self) -> PowerPcFixedPointExceptionRegister {
        self.fixed_point_exception_register
    }

    pub const fn decrementer(&self) -> u32 {
        self.decrementer
    }

    pub const fn pending_decrementer_exception(&self) -> bool {
        self.pending_decrementer_exception
    }

    pub fn set_fixed_point_exception_register(
        &mut self,
        fixed_point_exception_register: PowerPcFixedPointExceptionRegister,
    ) {
        self.fixed_point_exception_register = fixed_point_exception_register;
    }

    pub fn set_count_register(
        &mut self,
        count_register: u32,
    ) {
        self.count_register = count_register;
    }

    pub fn set_data_storage_interrupt_status_register(
        &mut self,
        data_storage_interrupt_status_register: u32,
    ) {
        self.data_storage_interrupt_status_register = data_storage_interrupt_status_register;
    }

    pub fn set_data_address_register(
        &mut self,
        data_address_register: u32,
    ) {
        self.data_address_register = data_address_register;
    }

    pub fn set_decrementer(
        &mut self,
        decrementer: u32,
    ) {
        self.decrementer = decrementer;
    }

    pub fn set_pending_decrementer_exception(
        &mut self,
        pending_decrementer_exception: bool,
    ) {
        self.pending_decrementer_exception = pending_decrementer_exception;
    }

    pub fn set_link_register(
        &mut self,
        link_register: u32,
    ) {
        self.link_register = link_register;
    }

    pub fn set_bat_register(
        &mut self,
        bat_register_index: usize,
        bat_register_value: u32,
    ) -> Result<(), DolrusError> {
        let bat_register = self
            .bat_registers
            .get_mut(bat_register_index)
            .ok_or_else(|| DolrusError::new(format!("broadway execution state BAT register index {bat_register_index} is out of range")))?;
        *bat_register = bat_register_value;
        Ok(())
    }

    pub fn set_hid0_register(
        &mut self,
        hid0_register: u32,
    ) {
        self.hid0_register = hid0_register;
    }

    pub fn set_hid1_register(
        &mut self,
        hid1_register: u32,
    ) {
        self.hid1_register = hid1_register;
    }

    pub fn set_hid2_register(
        &mut self,
        hid2_register: u32,
    ) {
        self.hid2_register = hid2_register;
    }

    pub fn set_sdr1(
        &mut self,
        sdr1: u32,
    ) {
        self.sdr1 = sdr1;
    }

    pub fn set_segment_register(
        &mut self,
        segment_register_index: usize,
        segment_register_value: u32,
    ) -> Result<(), DolrusError> {
        let segment_register = self
            .segment_registers
            .get_mut(segment_register_index)
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "broadway execution state segment register index {segment_register_index} is out of range"
                ))
            })?;
        *segment_register = segment_register_value;
        Ok(())
    }

    pub fn sprg_register(
        &self,
        sprg_register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.sprg_registers
            .get(sprg_register_index)
            .copied()
            .ok_or_else(|| DolrusError::new(format!("broadway execution state SPRG register index {sprg_register_index} is out of range")))
    }

    pub fn set_sprg_register(
        &mut self,
        sprg_register_index: usize,
        sprg_register_value: u32,
    ) -> Result<(), DolrusError> {
        let sprg_register = self
            .sprg_registers
            .get_mut(sprg_register_index)
            .ok_or_else(|| DolrusError::new(format!("broadway execution state SPRG register index {sprg_register_index} is out of range")))?;
        *sprg_register = sprg_register_value;
        Ok(())
    }

    pub const fn srr0(&self) -> u32 {
        self.srr0
    }

    pub fn set_srr0(
        &mut self,
        srr0: u32,
    ) {
        self.srr0 = srr0;
    }

    pub const fn srr1(&self) -> u32 {
        self.srr1
    }

    pub fn set_srr1(
        &mut self,
        srr1: u32,
    ) {
        self.srr1 = srr1;
    }

    pub const fn time_base(&self) -> u64 {
        self.time_base
    }

    pub fn set_time_base(
        &mut self,
        time_base: u64,
    ) {
        self.time_base = time_base;
    }

    pub const fn program_counter(&self) -> u32 {
        self.program_counter
    }

    pub fn set_program_counter(
        &mut self,
        program_counter: u32,
    ) {
        self.program_counter = program_counter;
    }
}

impl From<BroadwayLaunchState> for BroadwayExecutionState {
    fn from(launch_state: BroadwayLaunchState) -> Self {
        Self::new(
            launch_state.machine_state_register(),
            *launch_state.general_purpose_registers(),
            launch_state.link_register(),
            launch_state.program_counter(),
        )
    }
}
