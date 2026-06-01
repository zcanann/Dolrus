use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmHalfwordSignedDataTransferOpcode, Arm7tdmiMemoryAccessWidth, decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode,
};

const THUMB_REGISTER_OFFSET_LOAD_STORE_CLASS_MASK: u16 = 0xF200;
const THUMB_REGISTER_OFFSET_HALFWORD_SIGNED_CLASS_BITS: u16 = 0x5200;
const THUMB_REGISTER_OFFSET_SIGNED_HALFWORD_BIT: u16 = 1 << 11;
const THUMB_REGISTER_OFFSET_SIGNED_LOAD_BIT: u16 = 1 << 10;

pub(super) fn direct_safe_thumb_register_offset_load_value(
    opcode_bits: u16,
    loaded_value: u32,
) -> u32 {
    if opcode_bits & THUMB_REGISTER_OFFSET_LOAD_STORE_CLASS_MASK != THUMB_REGISTER_OFFSET_HALFWORD_SIGNED_CLASS_BITS
        || opcode_bits & THUMB_REGISTER_OFFSET_SIGNED_LOAD_BIT == 0
    {
        return loaded_value;
    }

    if opcode_bits & THUMB_REGISTER_OFFSET_SIGNED_HALFWORD_BIT == 0 {
        sign_extend_direct_safe_byte(loaded_value as u8)
    } else {
        sign_extend_direct_safe_halfword(loaded_value as u16)
    }
}

pub(super) fn direct_safe_arm_halfword_signed_load_value(
    opcode_bits: u32,
    load_address: u32,
    loaded_value: u32,
) -> Result<u32, DolrusError> {
    let Some(opcode) = decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits) else {
        return Err(DolrusError::new(
            "gba machine direct-safe ARM halfword/signed load plan could not decode during execution",
        ));
    };
    let loaded_halfword = Arm7tdmiMemoryAccessWidth::Halfword.apply_load_rotation(load_address, loaded_value);
    Ok(match opcode {
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword { .. } => loaded_halfword,
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte { .. } => sign_extend_direct_safe_byte(loaded_value as u8),
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword { .. } => {
            if load_address & 1 != 0 {
                sign_extend_direct_safe_byte(loaded_halfword as u8)
            } else {
                sign_extend_direct_safe_halfword(loaded_halfword as u16)
            }
        }
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword { .. } => {
            return Err(DolrusError::new(
                "gba machine direct-safe ARM halfword/signed load plan decoded as a store during execution",
            ));
        }
    })
}

fn sign_extend_direct_safe_byte(value: u8) -> u32 {
    i32::from(value as i8) as u32
}

fn sign_extend_direct_safe_halfword(value: u16) -> u32 {
    i32::from(value as i16) as u32
}
