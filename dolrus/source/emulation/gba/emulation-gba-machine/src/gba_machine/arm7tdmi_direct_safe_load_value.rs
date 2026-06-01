use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmHalfwordSignedDataTransferOpcode, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbLoadStoreOpcode, Arm7tdmiThumbLoadStoreOperation,
    decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode, decode_arm7tdmi_thumb_load_store_opcode,
};

pub(super) fn direct_safe_thumb_register_offset_load_value(
    opcode_bits: u16,
    load_address: u32,
    loaded_value: u32,
) -> u32 {
    let Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset { operation, .. }) = decode_arm7tdmi_thumb_load_store_opcode(opcode_bits) else {
        return loaded_value;
    };
    match operation {
        Arm7tdmiThumbLoadStoreOperation::LoadWord => Arm7tdmiMemoryAccessWidth::Word.apply_load_rotation(load_address, loaded_value),
        Arm7tdmiThumbLoadStoreOperation::LoadByte => loaded_value,
        Arm7tdmiThumbLoadStoreOperation::LoadHalfword => Arm7tdmiMemoryAccessWidth::Halfword.apply_load_rotation(load_address, loaded_value),
        Arm7tdmiThumbLoadStoreOperation::LoadSignedByte => sign_extend_direct_safe_byte(loaded_value as u8),
        Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword => {
            let loaded_halfword = Arm7tdmiMemoryAccessWidth::Halfword.apply_load_rotation(load_address, loaded_value);
            if load_address & 1 != 0 {
                sign_extend_direct_safe_byte(loaded_halfword as u8)
            } else {
                sign_extend_direct_safe_halfword(loaded_halfword as u16)
            }
        }
        Arm7tdmiThumbLoadStoreOperation::StoreWord | Arm7tdmiThumbLoadStoreOperation::StoreByte | Arm7tdmiThumbLoadStoreOperation::StoreHalfword => {
            loaded_value
        }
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
