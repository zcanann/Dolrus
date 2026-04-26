const ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_MASK: u32 = 0x0FBF_0FFF;
const ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_BITS: u32 = 0x010F_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_MASK: u32 = 0x0FB0_0FF0;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_BITS: u32 = 0x0120_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_MASK: u32 = 0x0FB0_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_BITS: u32 = 0x0320_0000;
const ARM_PROGRAM_STATUS_TRANSFER_SAVED_STATUS_REGISTER_BIT: u32 = 1 << 22;
const ARM_PROGRAM_STATUS_TRANSFER_FIELD_MASK_MASK: u32 = 0x000F_0000;
const ARM_PROGRAM_STATUS_TRANSFER_DESTINATION_REGISTER_MASK: u32 = 0x0000_F000;
const ARM_PROGRAM_STATUS_TRANSFER_ROTATE_RIGHT_MASK: u32 = 0x0000_0F00;
const ARM_PROGRAM_STATUS_TRANSFER_IMMEDIATE_MASK: u32 = 0x0000_00FF;
const ARM_PROGRAM_STATUS_TRANSFER_SOURCE_REGISTER_MASK: u32 = 0x0000_000F;
const ARM_PROGRAM_STATUS_TRANSFER_CONTROL_FIELD_BIT: u8 = 1 << 0;
const ARM_PROGRAM_STATUS_TRANSFER_FLAGS_FIELD_BIT: u8 = 1 << 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArmProgramStatusTransferOpcode {
    MoveFromProgramStatusRegister {
        source_status_register: ArmProgramStatusTransferStatusRegister,
        destination_register_index: usize,
    },
    MoveRegisterToProgramStatusRegister {
        destination_status_register: ArmProgramStatusTransferStatusRegister,
        field_mask: ArmProgramStatusTransferFieldMask,
        source_register_index: usize,
    },
    MoveImmediateToProgramStatusRegister {
        destination_status_register: ArmProgramStatusTransferStatusRegister,
        field_mask: ArmProgramStatusTransferFieldMask,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArmProgramStatusTransferStatusRegister {
    Current,
    Saved,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ArmProgramStatusTransferFieldMask {
    pub includes_control_bits: bool,
    pub includes_flag_bits: bool,
}

pub(crate) fn decode_arm_program_status_transfer_opcode(opcode: u32) -> Option<ArmProgramStatusTransferOpcode> {
    if let Some(read_opcode) = decode_arm_program_status_transfer_read_opcode(opcode) {
        return Some(read_opcode);
    }

    if let Some(write_register_opcode) = decode_arm_program_status_transfer_write_register_opcode(opcode) {
        return Some(write_register_opcode);
    }

    decode_arm_program_status_transfer_write_immediate_opcode(opcode)
}

fn decode_arm_program_status_transfer_read_opcode(opcode: u32) -> Option<ArmProgramStatusTransferOpcode> {
    if opcode & ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_MASK != ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_BITS {
        return None;
    }

    Some(ArmProgramStatusTransferOpcode::MoveFromProgramStatusRegister {
        source_status_register: decode_arm_program_status_transfer_status_register(opcode),
        destination_register_index: ((opcode & ARM_PROGRAM_STATUS_TRANSFER_DESTINATION_REGISTER_MASK) >> 12) as usize,
    })
}

fn decode_arm_program_status_transfer_write_register_opcode(opcode: u32) -> Option<ArmProgramStatusTransferOpcode> {
    if opcode & ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_MASK != ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_BITS {
        return None;
    }

    Some(ArmProgramStatusTransferOpcode::MoveRegisterToProgramStatusRegister {
        destination_status_register: decode_arm_program_status_transfer_status_register(opcode),
        field_mask: decode_arm_program_status_transfer_field_mask(opcode),
        source_register_index: (opcode & ARM_PROGRAM_STATUS_TRANSFER_SOURCE_REGISTER_MASK) as usize,
    })
}

fn decode_arm_program_status_transfer_write_immediate_opcode(opcode: u32) -> Option<ArmProgramStatusTransferOpcode> {
    if opcode & ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_MASK != ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_BITS {
        return None;
    }

    Some(ArmProgramStatusTransferOpcode::MoveImmediateToProgramStatusRegister {
        destination_status_register: decode_arm_program_status_transfer_status_register(opcode),
        field_mask: decode_arm_program_status_transfer_field_mask(opcode),
        rotate_right_bits: (((opcode & ARM_PROGRAM_STATUS_TRANSFER_ROTATE_RIGHT_MASK) >> 8) as u8).wrapping_mul(2),
        immediate_value: (opcode & ARM_PROGRAM_STATUS_TRANSFER_IMMEDIATE_MASK) as u8,
    })
}

fn decode_arm_program_status_transfer_status_register(opcode: u32) -> ArmProgramStatusTransferStatusRegister {
    if opcode & ARM_PROGRAM_STATUS_TRANSFER_SAVED_STATUS_REGISTER_BIT == 0 {
        ArmProgramStatusTransferStatusRegister::Current
    } else {
        ArmProgramStatusTransferStatusRegister::Saved
    }
}

fn decode_arm_program_status_transfer_field_mask(opcode: u32) -> ArmProgramStatusTransferFieldMask {
    let raw_field_mask = ((opcode & ARM_PROGRAM_STATUS_TRANSFER_FIELD_MASK_MASK) >> 16) as u8;

    ArmProgramStatusTransferFieldMask {
        includes_control_bits: raw_field_mask & ARM_PROGRAM_STATUS_TRANSFER_CONTROL_FIELD_BIT != 0,
        includes_flag_bits: raw_field_mask & ARM_PROGRAM_STATUS_TRANSFER_FLAGS_FIELD_BIT != 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ArmProgramStatusTransferFieldMask, ArmProgramStatusTransferOpcode, ArmProgramStatusTransferStatusRegister, decode_arm_program_status_transfer_opcode,
    };

    #[test]
    fn decodes_mrs_and_msr_register_and_immediate_forms() {
        assert_eq!(
            decode_arm_program_status_transfer_opcode(0xE10F_1000),
            Some(ArmProgramStatusTransferOpcode::MoveFromProgramStatusRegister {
                source_status_register: ArmProgramStatusTransferStatusRegister::Current,
                destination_register_index: 1,
            })
        );
        assert_eq!(
            decode_arm_program_status_transfer_opcode(0xE14F_2000),
            Some(ArmProgramStatusTransferOpcode::MoveFromProgramStatusRegister {
                source_status_register: ArmProgramStatusTransferStatusRegister::Saved,
                destination_register_index: 2,
            })
        );
        assert_eq!(
            decode_arm_program_status_transfer_opcode(0xE129_F003),
            Some(ArmProgramStatusTransferOpcode::MoveRegisterToProgramStatusRegister {
                destination_status_register: ArmProgramStatusTransferStatusRegister::Current,
                field_mask: ArmProgramStatusTransferFieldMask {
                    includes_control_bits: true,
                    includes_flag_bits: true,
                },
                source_register_index: 3,
            })
        );
        assert_eq!(
            decode_arm_program_status_transfer_opcode(0xE161_F002),
            Some(ArmProgramStatusTransferOpcode::MoveRegisterToProgramStatusRegister {
                destination_status_register: ArmProgramStatusTransferStatusRegister::Saved,
                field_mask: ArmProgramStatusTransferFieldMask {
                    includes_control_bits: true,
                    includes_flag_bits: false,
                },
                source_register_index: 2,
            })
        );
        assert_eq!(
            decode_arm_program_status_transfer_opcode(0xE328_F480),
            Some(ArmProgramStatusTransferOpcode::MoveImmediateToProgramStatusRegister {
                destination_status_register: ArmProgramStatusTransferStatusRegister::Current,
                field_mask: ArmProgramStatusTransferFieldMask {
                    includes_control_bits: false,
                    includes_flag_bits: true,
                },
                rotate_right_bits: 8,
                immediate_value: 0x80,
            })
        );
        assert_eq!(
            decode_arm_program_status_transfer_opcode(0x732E_0001),
            Some(ArmProgramStatusTransferOpcode::MoveImmediateToProgramStatusRegister {
                destination_status_register: ArmProgramStatusTransferStatusRegister::Current,
                field_mask: ArmProgramStatusTransferFieldMask {
                    includes_control_bits: false,
                    includes_flag_bits: true,
                },
                rotate_right_bits: 0,
                immediate_value: 0x01,
            })
        );
        assert_eq!(
            decode_arm_program_status_transfer_opcode(0xE369_F0F2),
            Some(ArmProgramStatusTransferOpcode::MoveImmediateToProgramStatusRegister {
                destination_status_register: ArmProgramStatusTransferStatusRegister::Saved,
                field_mask: ArmProgramStatusTransferFieldMask {
                    includes_control_bits: true,
                    includes_flag_bits: true,
                },
                rotate_right_bits: 0,
                immediate_value: 0xF2,
            })
        );
    }

    #[test]
    fn ignores_non_matching_opcodes() {
        assert_eq!(decode_arm_program_status_transfer_opcode(0xE3A0_0001), None);
        assert_eq!(decode_arm_program_status_transfer_opcode(0xEA00_0001), None);
        assert_eq!(decode_arm_program_status_transfer_opcode(0xE1A0_1092), None);
    }
}
