use common_errors::DolrusError;
use emulation_arm_core::{ArmProgramStatusRegister, ArmRegisterFile};
use emulation_arm_interpreter::{ArmExceptionKind, enter_exception};
use emulation_gba_io::GbaIoRegisterBank;

use crate::GbaInterruptKind;

pub const GBA_INTERRUPT_REQUEST_VECTOR_ADDRESS: u32 = 0x0000_0018;

pub fn enabled_pending_interrupts(register_bank: &GbaIoRegisterBank) -> u16 {
    register_bank.interrupt_enable() & register_bank.interrupt_request()
}

pub fn has_enabled_pending_interrupts(register_bank: &GbaIoRegisterBank) -> bool {
    enabled_pending_interrupts(register_bank) != 0
}

pub fn request_interrupt(
    register_bank: &mut GbaIoRegisterBank,
    interrupt_kind: GbaInterruptKind,
) {
    register_bank.request_interrupts(interrupt_kind.bit_mask());
}

pub fn should_service_pending_interrupt_request(
    register_bank: &GbaIoRegisterBank,
    program_status_register: ArmProgramStatusRegister,
) -> bool {
    register_bank.master_interrupt_enable() != 0 && !program_status_register.irq_disabled() && has_enabled_pending_interrupts(register_bank)
}

pub fn service_pending_interrupt_request(
    register_bank: &GbaIoRegisterBank,
    register_file: &mut ArmRegisterFile,
) -> Result<bool, DolrusError> {
    if !should_service_pending_interrupt_request(register_bank, register_file.program_status_register()) {
        return Ok(false);
    }

    enter_exception(register_file, ArmExceptionKind::InterruptRequest, GBA_INTERRUPT_REQUEST_VECTOR_ADDRESS)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmRegisterFile};
    use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GbaIoRegisterBank};

    use super::{
        enabled_pending_interrupts, has_enabled_pending_interrupts, request_interrupt, service_pending_interrupt_request,
        should_service_pending_interrupt_request,
    };
    use crate::GbaInterruptKind;

    #[test]
    fn raises_the_requested_interrupt_bit_in_if() {
        let mut register_bank = GbaIoRegisterBank::new();

        request_interrupt(&mut register_bank, GbaInterruptKind::Timer1);

        assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Timer1.bit_mask());
    }

    #[test]
    fn masks_pending_interrupts_to_the_enabled_ie_bits() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::Timer0.bit_mask(),
            )
            .unwrap();
        request_interrupt(&mut register_bank, GbaInterruptKind::VBlank);
        request_interrupt(&mut register_bank, GbaInterruptKind::Dma0);

        assert_eq!(enabled_pending_interrupts(&register_bank), GbaInterruptKind::VBlank.bit_mask());
        assert!(has_enabled_pending_interrupts(&register_bank));
    }

    #[test]
    fn requires_ime_an_enabled_request_and_an_unmasked_cpu_irq_flag_to_service_interrupts() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())
            .unwrap();
        request_interrupt(&mut register_bank, GbaInterruptKind::GamePak);

        let mut program_status_register = ArmRegisterFile::default().program_status_register();
        assert!(!should_service_pending_interrupt_request(&register_bank, program_status_register));

        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
            .unwrap();
        assert!(should_service_pending_interrupt_request(&register_bank, program_status_register));

        program_status_register.set_irq_disabled(true);
        assert!(!should_service_pending_interrupt_request(&register_bank, program_status_register));
    }

    #[test]
    fn enters_the_arm7tdmi_irq_vector_without_clearing_if() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())
            .unwrap();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
            .unwrap();
        request_interrupt(&mut register_bank, GbaInterruptKind::Timer0);

        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        program_status_register.set_zero(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0102)
            .unwrap();

        let interrupt_was_serviced = service_pending_interrupt_request(&register_bank, &mut register_file).unwrap();

        assert!(interrupt_was_serviced);
        assert_eq!(
            register_file
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            ArmPrivilegeMode::Irq
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Arm);
        assert!(register_file.program_status_register().irq_disabled());
        assert!(register_file.saved_program_status_register().unwrap().zero());
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x0800_0104);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0000_0020
        );
        assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::Timer0.bit_mask());
    }

    #[test]
    fn leaves_cpu_state_unchanged_when_interrupts_are_not_serviceable() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::VBlank.bit_mask())
            .unwrap();
        request_interrupt(&mut register_bank, GbaInterruptKind::VBlank);

        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0108)
            .unwrap();
        let expected_register_file = register_file.clone();

        let interrupt_was_serviced = service_pending_interrupt_request(&register_bank, &mut register_file).unwrap();

        assert!(!interrupt_was_serviced);
        assert_eq!(register_file, expected_register_file);
    }
}
