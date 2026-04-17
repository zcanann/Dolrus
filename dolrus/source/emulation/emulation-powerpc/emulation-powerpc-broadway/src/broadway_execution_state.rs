use common_errors::DolrusError;
use emulation_powerpc_core::{MachineStateRegister, PowerPcConditionRegister, PowerPcFixedPointExceptionRegister};
use emulation_powerpc_interpreter::{
    PowerPcConditionRegisterFieldMoveExecutionState, PowerPcConditionRegisterLogicalExecutionState, PowerPcConditionRegisterMoveExecutionState,
    PowerPcExceptionReturnExecutionState, PowerPcMachineStateRegisterMoveExecutionState, PowerPcProgramExceptionExecutionState,
    PowerPcSpecialPurposeRegisterMoveExecutionState, PowerPcSynchronizationExecutionState, PowerPcSystemCallExecutionState,
};

use crate::BroadwayLaunchState;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BroadwayExecutionState {
    machine_state_register: MachineStateRegister,
    general_purpose_registers: [u32; 32],
    condition_register: PowerPcConditionRegister,
    fixed_point_exception_register: PowerPcFixedPointExceptionRegister,
    count_register: u32,
    decrementer: u32,
    link_register: u32,
    sprg_registers: [u32; 4],
    srr0: u32,
    srr1: u32,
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
            decrementer: 0,
            link_register,
            sprg_registers: [0; 4],
            srr0: 0,
            srr1: 0,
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

    pub const fn count_register(&self) -> u32 {
        self.count_register
    }

    pub const fn fixed_point_exception_register(&self) -> PowerPcFixedPointExceptionRegister {
        self.fixed_point_exception_register
    }

    pub const fn decrementer(&self) -> u32 {
        self.decrementer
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

    pub fn set_decrementer(
        &mut self,
        decrementer: u32,
    ) {
        self.decrementer = decrementer;
    }

    pub fn set_link_register(
        &mut self,
        link_register: u32,
    ) {
        self.link_register = link_register;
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

    fn decrementer_value(&self) -> u32 {
        self.decrementer()
    }

    fn link_register_value(&self) -> u32 {
        self.link_register()
    }

    fn srr0_value(&self) -> u32 {
        self.srr0()
    }

    fn srr1_value(&self) -> u32 {
        self.srr1()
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

    fn set_decrementer_value(
        &mut self,
        decrementer: u32,
    ) {
        self.set_decrementer(decrementer);
    }

    fn set_link_register_value(
        &mut self,
        link_register: u32,
    ) {
        self.set_link_register(link_register);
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

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::{MachineStateRegister, PowerPcFixedPointExceptionRegister, PowerPcPrivilegeLevel};

    use crate::BroadwayLaunchState;

    use super::BroadwayExecutionState;

    #[test]
    fn builds_execution_state_from_a_ready_to_run_launch_snapshot() {
        let execution_state = BroadwayExecutionState::from(BroadwayLaunchState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [
                0,
                0x816F_FFF0,
                0,
                0x8000_3100,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            0,
            0x8000_3100,
        ));

        assert_eq!(execution_state.program_counter(), 0x8000_3100);
        assert_eq!(execution_state.link_register(), 0);
        assert_eq!(execution_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
        assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8000_3100);
        assert_eq!(execution_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
    }

    #[test]
    fn allows_mutating_the_broadway_execution_state() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );

        execution_state.set_machine_state_register(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true));
        execution_state
            .set_general_purpose_register(3, 0x8000_3200)
            .unwrap();
        execution_state.set_condition_register(0x2468_0000);
        execution_state.set_fixed_point_exception_register(PowerPcFixedPointExceptionRegister::new(true, false, true, 0x12));
        execution_state.set_count_register(0x8123_4567);
        execution_state.set_decrementer(0x8000_0010);
        execution_state.set_link_register(0x9000_0000);
        execution_state.set_sprg_register(2, 0x2468_ACE0).unwrap();
        execution_state.set_srr0(0x8000_3100);
        execution_state.set_srr1(0x0000_4030);
        execution_state.set_program_counter(0x8000_3200);

        assert_eq!(
            execution_state.machine_state_register(),
            MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true)
        );
        assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8000_3200);
        assert_eq!(execution_state.condition_register(), 0x2468_0000);
        assert_eq!(
            execution_state.fixed_point_exception_register(),
            PowerPcFixedPointExceptionRegister::new(true, false, true, 0x12)
        );
        assert_eq!(execution_state.count_register(), 0x8123_4567);
        assert_eq!(execution_state.decrementer(), 0x8000_0010);
        assert_eq!(execution_state.link_register(), 0x9000_0000);
        assert_eq!(execution_state.sprg_register(2).unwrap(), 0x2468_ACE0);
        assert_eq!(execution_state.srr0(), 0x8000_3100);
        assert_eq!(execution_state.srr1(), 0x0000_4030);
        assert_eq!(execution_state.program_counter(), 0x8000_3200);
        assert_eq!(execution_state.general_purpose_registers().len(), 32);
    }

    #[test]
    fn rejects_out_of_range_general_purpose_register_indexes() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );

        let read_error = execution_state.general_purpose_register(32).unwrap_err();
        let write_error = execution_state
            .set_general_purpose_register(32, 0x1234_5678)
            .unwrap_err();

        assert_eq!(read_error.message(), "broadway execution state register index 32 is out of range");
        assert_eq!(write_error.message(), "broadway execution state register index 32 is out of range");
    }

    #[test]
    fn reads_and_writes_condition_register_bits_and_fields() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );

        execution_state.set_condition_register(0x4000_0000);
        execution_state.set_condition_register_bit(2, true).unwrap();
        execution_state.set_condition_register_field(4, 0x2).unwrap();

        assert_eq!(execution_state.condition_register(), 0x6000_2000);
        assert_eq!(execution_state.condition_register_field(0).unwrap(), 0x6);
        assert_eq!(execution_state.condition_register_field(4).unwrap(), 0x2);
        assert!(execution_state.condition_register_bit(1).unwrap());
        assert!(execution_state.condition_register_bit(18).unwrap());
        assert!(execution_state.condition_register_bit(2).unwrap());
    }

    #[test]
    fn rejects_out_of_range_condition_register_indexes() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );

        let bit_error = execution_state.condition_register_bit(32).unwrap_err();
        let field_error = execution_state
            .set_condition_register_field(8, 0xF)
            .unwrap_err();

        assert_eq!(bit_error.message(), "powerpc condition register bit index 32 is out of range");
        assert_eq!(field_error.message(), "powerpc condition register field index 8 is out of range");
    }
}
