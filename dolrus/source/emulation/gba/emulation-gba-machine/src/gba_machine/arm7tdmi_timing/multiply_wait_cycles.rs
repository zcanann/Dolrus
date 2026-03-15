use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmRegisterFile};

const ARM_CONDITION_MASK: u32 = 0xF000_0000;
const ARM_SHORT_MULTIPLY_CLASS_MASK: u32 = 0x0FC0_00F0;
const ARM_SHORT_MULTIPLY_CLASS_BITS: u32 = 0x0000_0090;
const ARM_LONG_MULTIPLY_CLASS_MASK: u32 = 0x0F80_00F0;
const ARM_LONG_MULTIPLY_CLASS_BITS: u32 = 0x0080_0090;
const ARM_MULTIPLY_SIGNED_BIT: u32 = 1 << 22;
const ARM_MULTIPLY_ACCUMULATE_BIT: u32 = 1 << 21;
const ARM_MULTIPLY_HIGH_DESTINATION_REGISTER_MASK: u32 = 0x000F_0000;
const ARM_MULTIPLY_LOW_DESTINATION_REGISTER_MASK: u32 = 0x0000_F000;
const ARM_MULTIPLY_MULTIPLIER_REGISTER_MASK: u32 = 0x0000_0F00;

const THUMB_MULTIPLY_CLASS_MASK: u16 = 0xFFC0;
const THUMB_MULTIPLY_CLASS_BITS: u16 = 0x4340;

pub(crate) fn arm_instruction_multiply_wait_cycle_count(
    register_file: &ArmRegisterFile,
    opcode: u32,
) -> Result<Option<u32>, DolrusError> {
    if !arm_condition_passed(register_file, opcode) {
        return Ok(None);
    }

    if let Some(wait_cycle_count) = arm_short_multiply_wait_cycle_count(register_file, opcode)? {
        return Ok(Some(wait_cycle_count));
    }

    arm_long_multiply_wait_cycle_count(register_file, opcode)
}

pub(crate) fn thumb_instruction_multiply_wait_cycle_count(
    register_file: &ArmRegisterFile,
    opcode: u16,
) -> Result<Option<u32>, DolrusError> {
    if opcode & THUMB_MULTIPLY_CLASS_MASK != THUMB_MULTIPLY_CLASS_BITS {
        return Ok(None);
    }

    let destination_register_index = usize::from(opcode & 0x0007);
    let destination_value = register_file.read_register(destination_register_index)?;

    Ok(Some(signed_multiply_wait_cycle_count(destination_value, 0)))
}

fn arm_short_multiply_wait_cycle_count(
    register_file: &ArmRegisterFile,
    opcode: u32,
) -> Result<Option<u32>, DolrusError> {
    if opcode & ARM_SHORT_MULTIPLY_CLASS_MASK != ARM_SHORT_MULTIPLY_CLASS_BITS {
        return Ok(None);
    }

    let destination_register_index = ((opcode & ARM_MULTIPLY_HIGH_DESTINATION_REGISTER_MASK) >> 16) as usize;
    if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        return Ok(None);
    }

    let additional_wait_cycle_count = if opcode & ARM_MULTIPLY_ACCUMULATE_BIT == 0 { 0 } else { 1 };
    let multiplier_register_index = ((opcode & ARM_MULTIPLY_MULTIPLIER_REGISTER_MASK) >> 8) as usize;
    let multiplier_value = register_file.read_register(multiplier_register_index)?;

    Ok(Some(signed_multiply_wait_cycle_count(multiplier_value, additional_wait_cycle_count)))
}

fn arm_long_multiply_wait_cycle_count(
    register_file: &ArmRegisterFile,
    opcode: u32,
) -> Result<Option<u32>, DolrusError> {
    if opcode & ARM_LONG_MULTIPLY_CLASS_MASK != ARM_LONG_MULTIPLY_CLASS_BITS {
        return Ok(None);
    }

    let high_destination_register_index = ((opcode & ARM_MULTIPLY_HIGH_DESTINATION_REGISTER_MASK) >> 16) as usize;
    let low_destination_register_index = ((opcode & ARM_MULTIPLY_LOW_DESTINATION_REGISTER_MASK) >> 12) as usize;
    if high_destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX || low_destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        return Ok(None);
    }

    let multiplier_register_index = ((opcode & ARM_MULTIPLY_MULTIPLIER_REGISTER_MASK) >> 8) as usize;
    let multiplier_value = register_file.read_register(multiplier_register_index)?;
    let additional_wait_cycle_count = if opcode & ARM_MULTIPLY_ACCUMULATE_BIT == 0 { 1 } else { 2 };

    if opcode & ARM_MULTIPLY_SIGNED_BIT == 0 {
        Ok(Some(unsigned_multiply_wait_cycle_count(multiplier_value, additional_wait_cycle_count)))
    } else {
        Ok(Some(signed_multiply_wait_cycle_count(multiplier_value, additional_wait_cycle_count)))
    }
}

const fn signed_multiply_wait_cycle_count(
    multiplier_value: u32,
    base_wait_cycle_count: u32,
) -> u32 {
    if (multiplier_value & 0xFFFF_FF00) == 0 || (multiplier_value & 0xFFFF_FF00) == 0xFFFF_FF00 {
        base_wait_cycle_count + 1
    } else if (multiplier_value & 0xFFFF_0000) == 0 || (multiplier_value & 0xFFFF_0000) == 0xFFFF_0000 {
        base_wait_cycle_count + 2
    } else if (multiplier_value & 0xFF00_0000) == 0 || (multiplier_value & 0xFF00_0000) == 0xFF00_0000 {
        base_wait_cycle_count + 3
    } else {
        base_wait_cycle_count + 4
    }
}

const fn unsigned_multiply_wait_cycle_count(
    multiplier_value: u32,
    base_wait_cycle_count: u32,
) -> u32 {
    if multiplier_value & 0xFFFF_FF00 == 0 {
        base_wait_cycle_count + 1
    } else if multiplier_value & 0xFFFF_0000 == 0 {
        base_wait_cycle_count + 2
    } else if multiplier_value & 0xFF00_0000 == 0 {
        base_wait_cycle_count + 3
    } else {
        base_wait_cycle_count + 4
    }
}

fn arm_condition_passed(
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

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmRegisterFile;

    use super::{arm_instruction_multiply_wait_cycle_count, thumb_instruction_multiply_wait_cycle_count};

    #[test]
    fn arm_short_multiply_wait_cycles_follow_signed_multiplier_width() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(3, 0x0000_007F).unwrap();
        assert_eq!(arm_instruction_multiply_wait_cycle_count(&register_file, 0xE001_0392).unwrap(), Some(1));

        register_file.write_register(3, 0x1234_5678).unwrap();
        assert_eq!(arm_instruction_multiply_wait_cycle_count(&register_file, 0xE001_0392).unwrap(), Some(4));

        register_file.write_register(3, 0x0000_007F).unwrap();
        assert_eq!(arm_instruction_multiply_wait_cycle_count(&register_file, 0xE024_5392).unwrap(), Some(2));
    }

    #[test]
    fn arm_long_multiply_wait_cycles_apply_unsigned_and_accumulate_bases() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(3, 0x0000_00FF).unwrap();
        assert_eq!(arm_instruction_multiply_wait_cycle_count(&register_file, 0xE091_4392).unwrap(), Some(2));

        register_file.write_register(3, 0x1234_5678).unwrap();
        assert_eq!(arm_instruction_multiply_wait_cycle_count(&register_file, 0xE0A5_4392).unwrap(), Some(6));

        register_file.write_register(3, 0xFFFF_FF80).unwrap();
        assert_eq!(arm_instruction_multiply_wait_cycle_count(&register_file, 0xE0D1_4392).unwrap(), Some(2));
    }

    #[test]
    fn arm_multiply_wait_cycles_ignore_failed_conditions_and_program_counter_destinations() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_zero(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(3, 0x1234_5678).unwrap();

        assert_eq!(arm_instruction_multiply_wait_cycle_count(&register_file, 0x1001_0392).unwrap(), None);
        assert_eq!(arm_instruction_multiply_wait_cycle_count(&register_file, 0xE01F_0392).unwrap(), None);
        assert_eq!(arm_instruction_multiply_wait_cycle_count(&register_file, 0xE08F_4392).unwrap(), None);
    }

    #[test]
    fn thumb_multiply_wait_cycles_follow_destination_operand_width() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(1, 0x0000_007F).unwrap();
        assert_eq!(thumb_instruction_multiply_wait_cycle_count(&register_file, 0x4351).unwrap(), Some(1));

        register_file.write_register(1, 0x1234_5678).unwrap();
        assert_eq!(thumb_instruction_multiply_wait_cycle_count(&register_file, 0x4351).unwrap(), Some(4));
    }
}
