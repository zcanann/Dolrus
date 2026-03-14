use common_errors::DolrusError;

use crate::{
    ARM_GENERAL_REGISTER_COUNT, ARM_LINK_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterBank,
};

const BANKED_REGISTER_SLOT_COUNT: usize = 7;
const BANKED_STACK_POINTER_SLOT_INDEX: usize = 0;
const BANKED_LINK_REGISTER_SLOT_INDEX: usize = 1;
const BANKED_HIGH_REGISTER_SLOT_INDEX_START: usize = 2;
const FIQ_HIGH_REGISTER_INDEX_START: usize = 8;
const FIQ_HIGH_REGISTER_COUNT: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArmRegisterFile {
    pub general_registers: [u32; ARM_GENERAL_REGISTER_COUNT],
    pub cpsr: ArmProgramStatusRegister,
    pub spsr: ArmProgramStatusRegister,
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
    pub fn set_privilege_mode(
        &mut self,
        new_privilege_mode: ArmPrivilegeMode,
    ) -> Result<(), DolrusError> {
        let previous_privilege_mode = self.cpsr.try_privilege_mode()?;
        self.switch_register_bank(previous_privilege_mode, new_privilege_mode);
        self.cpsr.set_privilege_mode(new_privilege_mode);
        Ok(())
    }

    pub fn apply_cpsr(
        &mut self,
        new_program_status_register: ArmProgramStatusRegister,
    ) -> Result<(), DolrusError> {
        let previous_privilege_mode = self.cpsr.try_privilege_mode()?;
        let new_privilege_mode = new_program_status_register.try_privilege_mode()?;

        self.switch_register_bank(previous_privilege_mode, new_privilege_mode);
        self.cpsr = new_program_status_register;
        Ok(())
    }

    fn switch_register_bank(
        &mut self,
        previous_privilege_mode: ArmPrivilegeMode,
        new_privilege_mode: ArmPrivilegeMode,
    ) {
        let previous_register_bank = previous_privilege_mode.register_bank();
        let new_register_bank = new_privilege_mode.register_bank();

        if previous_register_bank == new_register_bank {
            return;
        }

        if previous_register_bank == ArmRegisterBank::Fiq || new_register_bank == ArmRegisterBank::Fiq {
            let previous_high_register_bank = if previous_register_bank == ArmRegisterBank::Fiq {
                ArmRegisterBank::Fiq
            } else {
                ArmRegisterBank::None
            };
            let new_high_register_bank = if new_register_bank == ArmRegisterBank::Fiq {
                ArmRegisterBank::Fiq
            } else {
                ArmRegisterBank::None
            };

            for high_register_offset in 0..FIQ_HIGH_REGISTER_COUNT {
                let banked_slot_index = BANKED_HIGH_REGISTER_SLOT_INDEX_START + high_register_offset;
                let general_register_index = FIQ_HIGH_REGISTER_INDEX_START + high_register_offset;

                self.banked_registers[previous_high_register_bank.index()][banked_slot_index] = self.general_registers[general_register_index];
                self.general_registers[general_register_index] = self.banked_registers[new_high_register_bank.index()][banked_slot_index];
            }
        }

        self.banked_registers[previous_register_bank.index()][BANKED_STACK_POINTER_SLOT_INDEX] = self.general_registers[ARM_STACK_POINTER_REGISTER_INDEX];
        self.banked_registers[previous_register_bank.index()][BANKED_LINK_REGISTER_SLOT_INDEX] = self.general_registers[ARM_LINK_REGISTER_INDEX];
        self.general_registers[ARM_STACK_POINTER_REGISTER_INDEX] = self.banked_registers[new_register_bank.index()][BANKED_STACK_POINTER_SLOT_INDEX];
        self.general_registers[ARM_LINK_REGISTER_INDEX] = self.banked_registers[new_register_bank.index()][BANKED_LINK_REGISTER_SLOT_INDEX];

        self.banked_saved_program_status_registers[previous_register_bank.index()] = self.spsr;
        self.spsr = self.banked_saved_program_status_registers[new_register_bank.index()];
    }
}

#[cfg(test)]
mod tests {
    use super::ArmRegisterFile;
    use crate::{ARM_LINK_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

    #[test]
    fn switches_banked_stack_pointer_and_link_registers() {
        let mut register_file = ArmRegisterFile::default();
        register_file.general_registers[ARM_STACK_POINTER_REGISTER_INDEX] = 0x0300_7F00;
        register_file.general_registers[ARM_LINK_REGISTER_INDEX] = 0x0800_0010;

        register_file.set_privilege_mode(ArmPrivilegeMode::Irq).unwrap();

        assert_eq!(register_file.general_registers[ARM_STACK_POINTER_REGISTER_INDEX], 0);
        assert_eq!(register_file.general_registers[ARM_LINK_REGISTER_INDEX], 0);

        register_file.general_registers[ARM_STACK_POINTER_REGISTER_INDEX] = 0x0300_7FA0;
        register_file.general_registers[ARM_LINK_REGISTER_INDEX] = 0x0800_0038;
        register_file.spsr = ArmProgramStatusRegister::from_bits(0xA000_001F);

        register_file
            .set_privilege_mode(ArmPrivilegeMode::System)
            .unwrap();

        assert_eq!(register_file.general_registers[ARM_STACK_POINTER_REGISTER_INDEX], 0x0300_7F00);
        assert_eq!(register_file.general_registers[ARM_LINK_REGISTER_INDEX], 0x0800_0010);

        register_file.set_privilege_mode(ArmPrivilegeMode::Irq).unwrap();

        assert_eq!(register_file.general_registers[ARM_STACK_POINTER_REGISTER_INDEX], 0x0300_7FA0);
        assert_eq!(register_file.general_registers[ARM_LINK_REGISTER_INDEX], 0x0800_0038);
        assert_eq!(register_file.spsr.bits(), 0xA000_001F);
    }

    #[test]
    fn switches_fiq_banked_high_registers() {
        let mut register_file = ArmRegisterFile::default();

        for high_register_offset in 0..5 {
            register_file.general_registers[8 + high_register_offset] = 0x10 + high_register_offset as u32;
        }

        register_file.set_privilege_mode(ArmPrivilegeMode::Fiq).unwrap();

        for high_register_offset in 0..5 {
            assert_eq!(register_file.general_registers[8 + high_register_offset], 0);
            register_file.general_registers[8 + high_register_offset] = 0x80 + high_register_offset as u32;
        }

        register_file
            .set_privilege_mode(ArmPrivilegeMode::System)
            .unwrap();

        for high_register_offset in 0..5 {
            assert_eq!(register_file.general_registers[8 + high_register_offset], 0x10 + high_register_offset as u32);
        }

        register_file.set_privilege_mode(ArmPrivilegeMode::Fiq).unwrap();

        for high_register_offset in 0..5 {
            assert_eq!(register_file.general_registers[8 + high_register_offset], 0x80 + high_register_offset as u32);
        }
    }

    #[test]
    fn applies_cpsr_and_switches_banks_together() {
        let mut register_file = ArmRegisterFile::default();
        register_file.general_registers[ARM_STACK_POINTER_REGISTER_INDEX] = 0x0300_7F00;
        register_file.general_registers[ARM_LINK_REGISTER_INDEX] = 0x0800_0010;

        let mut irq_thumb_program_status_register = ArmProgramStatusRegister::from_bits(0);
        irq_thumb_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        irq_thumb_program_status_register.set_irq_disabled(true);
        irq_thumb_program_status_register.set_privilege_mode(ArmPrivilegeMode::Irq);

        register_file
            .apply_cpsr(irq_thumb_program_status_register)
            .unwrap();

        assert_eq!(register_file.cpsr, irq_thumb_program_status_register);
        assert_eq!(register_file.general_registers[ARM_STACK_POINTER_REGISTER_INDEX], 0);
        assert_eq!(register_file.general_registers[ARM_LINK_REGISTER_INDEX], 0);
    }

    #[test]
    fn rejects_bank_switch_when_current_cpsr_mode_bits_are_invalid() {
        let mut register_file = ArmRegisterFile::default();
        register_file.cpsr = ArmProgramStatusRegister::from_bits(0);

        let error = register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap_err();

        assert_eq!(error.message(), "arm privilege mode bits 0x00 are invalid");
    }
}
