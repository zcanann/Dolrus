use emulation_arm_core::ArmRegisterFile;

const ARM_CONDITION_MASK: u32 = 0xF000_0000;

pub(super) fn arm_condition_passed(
    register_file: &ArmRegisterFile,
    opcode: u32,
) -> bool {
    let program_status_register = register_file.program_status_register();

    match ((opcode & ARM_CONDITION_MASK) >> 28) as u8 {
        0x0 => program_status_register.zero(),
        0x1 => !program_status_register.zero(),
        0x2 => program_status_register.carry(),
        0x3 => !program_status_register.carry(),
        0x4 => program_status_register.negative(),
        0x5 => !program_status_register.negative(),
        0x6 => program_status_register.overflow(),
        0x7 => !program_status_register.overflow(),
        0x8 => program_status_register.carry() && !program_status_register.zero(),
        0x9 => !program_status_register.carry() || program_status_register.zero(),
        0xA => program_status_register.negative() == program_status_register.overflow(),
        0xB => program_status_register.negative() != program_status_register.overflow(),
        0xC => !program_status_register.zero() && program_status_register.negative() == program_status_register.overflow(),
        0xD => program_status_register.zero() || program_status_register.negative() != program_status_register.overflow(),
        0xE => true,
        _ => false,
    }
}
