use emulation_arm_arm7tdmi::{Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbLoadStoreOperation};

pub(super) const fn thumb_load_store_operation_access_width(operation: Arm7tdmiThumbLoadStoreOperation) -> Arm7tdmiMemoryAccessWidth {
    match operation {
        Arm7tdmiThumbLoadStoreOperation::LoadByte | Arm7tdmiThumbLoadStoreOperation::LoadSignedByte | Arm7tdmiThumbLoadStoreOperation::StoreByte => {
            Arm7tdmiMemoryAccessWidth::Byte
        }
        Arm7tdmiThumbLoadStoreOperation::LoadHalfword
        | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword
        | Arm7tdmiThumbLoadStoreOperation::StoreHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
        Arm7tdmiThumbLoadStoreOperation::LoadWord | Arm7tdmiThumbLoadStoreOperation::StoreWord => Arm7tdmiMemoryAccessWidth::Word,
    }
}

pub(super) const fn thumb_load_store_operation_is_direct_safe_load(operation: Arm7tdmiThumbLoadStoreOperation) -> bool {
    matches!(
        operation,
        Arm7tdmiThumbLoadStoreOperation::LoadWord
            | Arm7tdmiThumbLoadStoreOperation::LoadByte
            | Arm7tdmiThumbLoadStoreOperation::LoadHalfword
            | Arm7tdmiThumbLoadStoreOperation::LoadSignedByte
            | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword
    )
}

pub(super) const fn thumb_load_store_operation_is_direct_safe_store(operation: Arm7tdmiThumbLoadStoreOperation) -> bool {
    matches!(
        operation,
        Arm7tdmiThumbLoadStoreOperation::StoreWord | Arm7tdmiThumbLoadStoreOperation::StoreByte | Arm7tdmiThumbLoadStoreOperation::StoreHalfword
    )
}

pub(super) const fn direct_safe_arm_indexed_transfer_address(
    base_address: u32,
    offset_value: u32,
    add_offset: bool,
) -> u32 {
    if add_offset {
        base_address.wrapping_add(offset_value)
    } else {
        base_address.wrapping_sub(offset_value)
    }
}
