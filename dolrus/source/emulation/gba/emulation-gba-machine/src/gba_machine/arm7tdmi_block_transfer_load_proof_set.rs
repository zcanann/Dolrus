use super::arm7tdmi_execution_region_facts::GbaMachineDirectSafeLoadProof;
use emulation_gba_memory::GbaMemoryMapDirectSafeStoreSurface;

pub(super) const ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT: usize = 16;
pub(super) const THUMB_BLOCK_TRANSFER_MAX_REGISTER_COUNT: usize = 8;

pub(super) const fn empty_direct_safe_thumb_block_transfer_load_proofs() -> [Option<GbaMachineDirectSafeLoadProof>; THUMB_BLOCK_TRANSFER_MAX_REGISTER_COUNT] {
    [None; THUMB_BLOCK_TRANSFER_MAX_REGISTER_COUNT]
}

pub(super) const fn empty_direct_safe_thumb_block_transfer_store_surfaces()
-> [Option<GbaMemoryMapDirectSafeStoreSurface>; THUMB_BLOCK_TRANSFER_MAX_REGISTER_COUNT] {
    [None; THUMB_BLOCK_TRANSFER_MAX_REGISTER_COUNT]
}

pub(in crate::gba_machine) const fn empty_direct_safe_arm_block_transfer_load_proofs()
-> [Option<GbaMachineDirectSafeLoadProof>; ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT] {
    [None; ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT]
}

pub(in crate::gba_machine) const fn empty_direct_safe_arm_block_transfer_store_surfaces()
-> [Option<GbaMemoryMapDirectSafeStoreSurface>; ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT] {
    [None; ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT]
}
