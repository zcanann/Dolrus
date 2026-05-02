use common_errors::DolrusError;

use crate::{ARM_GENERAL_REGISTER_COUNT, ARM_LINK_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmPrivilegeMode, ArmProgramStatusRegister};

const BANKED_REGISTER_SLOT_COUNT: usize = 7;
const BANKED_STACK_POINTER_SLOT_INDEX: usize = 0;
const BANKED_LINK_REGISTER_SLOT_INDEX: usize = 1;
const BANKED_HIGH_REGISTER_SLOT_INDEX_START: usize = 2;
const FIQ_HIGH_REGISTER_INDEX_START: usize = 8;
const FIQ_HIGH_REGISTER_COUNT: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArmRegisterFile {
    general_registers: [u32; ARM_GENERAL_REGISTER_COUNT],
    cpsr: ArmProgramStatusRegister,
    spsr: ArmProgramStatusRegister,
    banked_registers: [[u32; BANKED_REGISTER_SLOT_COUNT]; 6],
    banked_saved_program_status_registers: [ArmProgramStatusRegister; 6],
}

impl Default for ArmRegisterFile {
    fn default() -> Self {
        let mut current_program_status_register = ArmProgramStatusRegister::default();
        current_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);

        Self {
            general_registers: [0; ARM_GENERAL_REGISTER_COUNT],
            cpsr: current_program_status_register,
            spsr: ArmProgramStatusRegister::default(),
            banked_registers: [[0; BANKED_REGISTER_SLOT_COUNT]; 6],
            banked_saved_program_status_registers: [ArmProgramStatusRegister::default(); 6],
        }
    }
}

impl ArmRegisterFile {
    #[inline(always)]
    pub fn read_register(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError> {
        self.general_registers
            .get(register_index)
            .copied()
            .ok_or_else(|| invalid_register_index_error(register_index))
    }

    #[inline(always)]
    pub fn write_register(
        &mut self,
        register_index: usize,
        value: u32,
    ) -> Result<(), DolrusError> {
        let register_slot = self
            .general_registers
            .get_mut(register_index)
            .ok_or_else(|| invalid_register_index_error(register_index))?;
        *register_slot = value;
        Ok(())
    }

    #[inline(always)]
    pub const fn program_status_register(&self) -> ArmProgramStatusRegister {
        self.cpsr
    }

    pub fn saved_program_status_register(&self) -> Result<ArmProgramStatusRegister, DolrusError> {
        Ok(self.spsr)
    }

    pub fn set_saved_program_status_register(
        &mut self,
        saved_program_status_register: ArmProgramStatusRegister,
    ) -> Result<(), DolrusError> {
        self.spsr = saved_program_status_register;
        Ok(())
    }

    pub fn set_privilege_mode(
        &mut self,
        new_privilege_mode: ArmPrivilegeMode,
    ) -> Result<(), DolrusError> {
        let previous_privilege_mode = self.current_privilege_mode()?;
        self.switch_register_bank(previous_privilege_mode, new_privilege_mode);
        self.cpsr.set_privilege_mode(new_privilege_mode);
        Ok(())
    }

    pub fn apply_cpsr(
        &mut self,
        new_program_status_register: ArmProgramStatusRegister,
    ) -> Result<(), DolrusError> {
        let previous_privilege_mode = self.current_privilege_mode()?;
        let new_privilege_mode = new_program_status_register.try_privilege_mode()?;

        self.switch_register_bank(previous_privilege_mode, new_privilege_mode);
        self.cpsr = new_program_status_register;
        Ok(())
    }

    fn current_privilege_mode(&self) -> Result<ArmPrivilegeMode, DolrusError> {
        self.cpsr.try_privilege_mode()
    }

    fn switch_register_bank(
        &mut self,
        previous_privilege_mode: ArmPrivilegeMode,
        new_privilege_mode: ArmPrivilegeMode,
    ) {
        let previous_register_bank_index = previous_privilege_mode.bank_slot_index();
        let new_register_bank_index = new_privilege_mode.bank_slot_index();

        if previous_register_bank_index == new_register_bank_index {
            return;
        }

        if previous_privilege_mode.uses_fiq_banked_high_registers() || new_privilege_mode.uses_fiq_banked_high_registers() {
            let previous_high_register_bank_index = if previous_privilege_mode.uses_fiq_banked_high_registers() {
                previous_register_bank_index
            } else {
                ArmPrivilegeMode::System.bank_slot_index()
            };
            let new_high_register_bank_index = if new_privilege_mode.uses_fiq_banked_high_registers() {
                new_register_bank_index
            } else {
                ArmPrivilegeMode::System.bank_slot_index()
            };

            for high_register_offset in 0..FIQ_HIGH_REGISTER_COUNT {
                let banked_slot_index = BANKED_HIGH_REGISTER_SLOT_INDEX_START + high_register_offset;
                let general_register_index = FIQ_HIGH_REGISTER_INDEX_START + high_register_offset;

                self.banked_registers[previous_high_register_bank_index][banked_slot_index] = self.general_registers[general_register_index];
                self.general_registers[general_register_index] = self.banked_registers[new_high_register_bank_index][banked_slot_index];
            }
        }

        self.banked_registers[previous_register_bank_index][BANKED_STACK_POINTER_SLOT_INDEX] = self.general_registers[ARM_STACK_POINTER_REGISTER_INDEX];
        self.banked_registers[previous_register_bank_index][BANKED_LINK_REGISTER_SLOT_INDEX] = self.general_registers[ARM_LINK_REGISTER_INDEX];
        self.general_registers[ARM_STACK_POINTER_REGISTER_INDEX] = self.banked_registers[new_register_bank_index][BANKED_STACK_POINTER_SLOT_INDEX];
        self.general_registers[ARM_LINK_REGISTER_INDEX] = self.banked_registers[new_register_bank_index][BANKED_LINK_REGISTER_SLOT_INDEX];

        self.banked_saved_program_status_registers[previous_register_bank_index] = self.spsr;
        self.spsr = self.banked_saved_program_status_registers[new_register_bank_index];
    }
}

fn invalid_register_index_error(register_index: usize) -> DolrusError {
    DolrusError::new(format!(
        "arm register index {register_index} is out of range 0..{}",
        ARM_GENERAL_REGISTER_COUNT - 1
    ))
}

#[cfg(test)]
mod tests {
    use super::ArmRegisterFile;
    use crate::{
        ARM_GENERAL_REGISTER_COUNT, ARM_LINK_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister,
    };

    #[test]
    fn switches_banked_stack_pointer_and_link_registers() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7F00)
            .unwrap();
        register_file
            .write_register(ARM_LINK_REGISTER_INDEX, 0x0800_0010)
            .unwrap();

        register_file.set_privilege_mode(ArmPrivilegeMode::Irq).unwrap();

        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0
        );
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0);

        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7FA0)
            .unwrap();
        register_file
            .write_register(ARM_LINK_REGISTER_INDEX, 0x0800_0038)
            .unwrap();
        register_file
            .set_saved_program_status_register(ArmProgramStatusRegister::from_bits(0xA000_001F))
            .unwrap();

        register_file
            .set_privilege_mode(ArmPrivilegeMode::System)
            .unwrap();

        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7F00
        );
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0800_0010);

        register_file.set_privilege_mode(ArmPrivilegeMode::Irq).unwrap();

        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7FA0
        );
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0800_0038);
        assert_eq!(register_file.saved_program_status_register().unwrap().bits(), 0xA000_001F);
    }

    #[test]
    fn switches_fiq_banked_high_registers() {
        let mut register_file = ArmRegisterFile::default();

        for high_register_offset in 0..5 {
            register_file
                .write_register(8 + high_register_offset, 0x10 + high_register_offset as u32)
                .unwrap();
        }

        register_file.set_privilege_mode(ArmPrivilegeMode::Fiq).unwrap();

        for high_register_offset in 0..5 {
            assert_eq!(register_file.read_register(8 + high_register_offset).unwrap(), 0);
            register_file
                .write_register(8 + high_register_offset, 0x80 + high_register_offset as u32)
                .unwrap();
        }

        register_file
            .set_privilege_mode(ArmPrivilegeMode::System)
            .unwrap();

        for high_register_offset in 0..5 {
            assert_eq!(
                register_file.read_register(8 + high_register_offset).unwrap(),
                0x10 + high_register_offset as u32
            );
        }

        register_file.set_privilege_mode(ArmPrivilegeMode::Fiq).unwrap();

        for high_register_offset in 0..5 {
            assert_eq!(
                register_file.read_register(8 + high_register_offset).unwrap(),
                0x80 + high_register_offset as u32
            );
        }
    }

    #[test]
    fn applies_cpsr_and_switches_banks_together() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7F00)
            .unwrap();
        register_file
            .write_register(ARM_LINK_REGISTER_INDEX, 0x0800_0010)
            .unwrap();

        let mut irq_thumb_program_status_register = ArmProgramStatusRegister::from_bits(0);
        irq_thumb_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        irq_thumb_program_status_register.set_irq_disabled(true);
        irq_thumb_program_status_register.set_privilege_mode(ArmPrivilegeMode::Irq);

        register_file
            .apply_cpsr(irq_thumb_program_status_register)
            .unwrap();

        assert_eq!(register_file.program_status_register(), irq_thumb_program_status_register);
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0
        );
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0);
    }

    #[test]
    fn preserves_unrecognized_cpsr_mode_bits_on_the_shared_bank() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7E00)
            .unwrap();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7FA0)
            .unwrap();

        let program_status_register = ArmProgramStatusRegister::from_bits(0xA000_001C);

        register_file.apply_cpsr(program_status_register).unwrap();

        assert_eq!(register_file.program_status_register(), program_status_register);
        assert_eq!(
            register_file
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            ArmPrivilegeMode::Unrecognized(0x1C)
        );
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7E00
        );
    }

    #[test]
    fn rejects_invalid_register_indices() {
        let mut register_file = ArmRegisterFile::default();

        let read_error = register_file
            .read_register(ARM_GENERAL_REGISTER_COUNT)
            .unwrap_err();
        let write_error = register_file
            .write_register(ARM_GENERAL_REGISTER_COUNT, 0x1234_5678)
            .unwrap_err();

        assert_eq!(read_error.message(), "arm register index 16 is out of range 0..15");
        assert_eq!(write_error.message(), "arm register index 16 is out of range 0..15");
    }

    #[test]
    fn exposes_a_saved_program_status_register_shadow_in_user_and_system_modes() {
        let mut register_file = ArmRegisterFile::default();

        assert_eq!(register_file.saved_program_status_register().unwrap().bits(), 0);

        register_file
            .set_saved_program_status_register(ArmProgramStatusRegister::from_bits(0xFFFF_FFFF))
            .unwrap();

        assert_eq!(register_file.saved_program_status_register().unwrap().bits(), 0xFFFF_FFFF);
    }
}
