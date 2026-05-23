use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmBlockDataTransferBaseWriteback, Arm7tdmiArmBlockDataTransferRegisterWalkPlan, Arm7tdmiMemoryAccessWidth,
    Arm7tdmiThumbBlockDataTransferBaseWriteback, Arm7tdmiThumbBlockDataTransferRegisterWalkPlan,
};
use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;
use emulation_gba_memory::GbaMemoryMapDirectSafeStoreSurface;

use super::arm7tdmi_block_memory_plan::{
    GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies, GbaMachineArm7tdmiDirectSafeBlockMemoryEffect, GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind,
};
use super::arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind;
use super::arm7tdmi_block_transfer_address::{trusted_block_transfer_word_address, trusted_thumb_block_transfer_word_address};
use super::arm7tdmi_block_transfer_surface_set::{ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT, THUMB_BLOCK_TRANSFER_MAX_REGISTER_COUNT};
use super::arm7tdmi_execution_region_facts::GbaMachineDirectSafeLoadProof;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan {
    pub(super) base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback,
    pub(super) register_list: u16,
    pub(super) register_walk_plan: Arm7tdmiThumbBlockDataTransferRegisterWalkPlan,
    pub(super) start_address: u32,
    pub(super) surface_set: GbaMachineArm7tdmiDirectSafeThumbBlockTransferSurfaceSet,
    pub(super) transfer_word_count: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet<const REGISTER_COUNT: usize> {
    Load([Option<GbaMachineDirectSafeLoadProof>; REGISTER_COUNT]),
    Store([Option<GbaMemoryMapDirectSafeStoreSurface>; REGISTER_COUNT]),
}

pub(super) type GbaMachineArm7tdmiDirectSafeThumbBlockTransferSurfaceSet =
    GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet<THUMB_BLOCK_TRANSFER_MAX_REGISTER_COUNT>;
pub(super) type GbaMachineArm7tdmiDirectSafeArmBlockTransferSurfaceSet =
    GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet<ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiSafeIoThumbBlockStorePlan {
    pub(super) base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback,
    pub(super) register_list: u16,
    pub(super) register_walk_plan: Arm7tdmiThumbBlockDataTransferRegisterWalkPlan,
    pub(super) requires_post_instruction_dma_service: bool,
    pub(super) requires_runtime_flush_after_store: bool,
    pub(super) start_address: u32,
    pub(super) transfer_word_count: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan {
    pub(super) base_register_index: usize,
    pub(super) base_writeback: Option<Arm7tdmiArmBlockDataTransferBaseWriteback>,
    pub(super) register_list: u16,
    pub(super) register_walk_plan: Arm7tdmiArmBlockDataTransferRegisterWalkPlan,
    pub(super) start_address: u32,
    pub(super) surface_set: GbaMachineArm7tdmiDirectSafeArmBlockTransferSurfaceSet,
    pub(super) transfer_word_count: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiSafeIoArmHalfwordStorePlan {
    pub(super) address: u32,
    pub(super) base_writeback: Option<GbaMachineArm7tdmiSafeIoArmBaseWriteback>,
    pub(super) dependencies: GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies,
    pub(super) memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    pub(super) requires_runtime_flush_after_store: bool,
    pub(super) source_register_index: usize,
    pub(super) stored_value: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiSafeIoArmBaseWriteback {
    pub(super) register_index: usize,
    pub(super) value: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiSafeIoThumbStorePlan {
    pub(super) address: u32,
    pub(super) access_width: Arm7tdmiMemoryAccessWidth,
    pub(super) data_register_index: usize,
    pub(super) dependencies: GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies,
    pub(super) memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    pub(super) requires_post_instruction_dma_service: bool,
    pub(super) requires_runtime_flush_after_store: bool,
    pub(super) stored_value: u32,
}

impl GbaMachineArm7tdmiDirectSafeThumbBlockTransferPlan {
    pub(super) const fn effect(&self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        let effect_kind = self.surface_set.effect_kind();
        GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbBlockDataTransfer,
            effect_kind,
            self.start_address,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(direct_safe_thumb_block_transfer_register_mask(self.base_writeback.register_index), false),
            self.base_writeback.register_index,
            self.written_register_mask(),
        )
    }

    const fn written_register_mask(&self) -> u16 {
        let base_and_pc_mask = direct_safe_thumb_block_transfer_register_mask(self.base_writeback.register_index)
            | direct_safe_thumb_block_transfer_register_mask(ARM_PROGRAM_COUNTER_REGISTER_INDEX);
        match self.surface_set {
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Load(_) => base_and_pc_mask | self.register_list,
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Store(_) => base_and_pc_mask,
        }
    }

    pub(super) const fn is_load(&self) -> bool {
        self.surface_set.is_load()
    }

    pub(super) fn load_proof_for_transfer(
        &self,
        transfer_index: u8,
    ) -> Result<&GbaMachineDirectSafeLoadProof, DolrusError> {
        match &self.surface_set {
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Load(load_proofs) => load_proofs
                .get(usize::from(transfer_index))
                .and_then(Option::as_ref)
                .ok_or_else(|| DolrusError::new("gba machine direct-safe Thumb block-transfer load plan was missing a cached load proof")),
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Store(_) => Err(DolrusError::new(
                "gba machine direct-safe Thumb block-transfer store plan was asked for a load proof",
            )),
        }
    }

    pub(super) fn store_surface_for_transfer(
        &self,
        transfer_index: u8,
    ) -> Result<GbaMemoryMapDirectSafeStoreSurface, DolrusError> {
        match &self.surface_set {
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Load(_) => Err(DolrusError::new(
                "gba machine direct-safe Thumb block-transfer load plan was asked for a store surface",
            )),
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Store(store_surfaces) => store_surfaces
                .get(usize::from(transfer_index))
                .copied()
                .flatten()
                .ok_or_else(|| DolrusError::new("gba machine direct-safe Thumb block-transfer store plan was missing a cached store surface")),
        }
    }

    pub(super) fn trusted_transfer_address(
        &self,
        transfer_index: u8,
    ) -> u32 {
        trusted_thumb_block_transfer_word_address(self.start_address, transfer_index)
    }
}

impl GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan {
    pub(super) const fn effect(&self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        let effect_kind = self.surface_set.effect_kind();
        GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmBlockDataTransfer,
            effect_kind,
            self.start_address,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(direct_safe_block_transfer_register_mask(self.base_register_index), false),
            self.base_register_index,
            self.written_register_mask(),
        )
    }

    const fn written_register_mask(&self) -> u16 {
        let pc_mask = direct_safe_block_transfer_register_mask(ARM_PROGRAM_COUNTER_REGISTER_INDEX);
        let base_writeback_mask = match self.base_writeback {
            Some(base_writeback) => direct_safe_block_transfer_register_mask(base_writeback.register_index),
            None => 0,
        };
        match self.surface_set {
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Load(_) => pc_mask | base_writeback_mask | self.register_list,
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Store(_) => pc_mask | base_writeback_mask,
        }
    }

    pub(super) const fn is_load(&self) -> bool {
        self.surface_set.is_load()
    }

    pub(super) fn load_proof_for_transfer(
        &self,
        transfer_index: u8,
    ) -> Result<&GbaMachineDirectSafeLoadProof, DolrusError> {
        match &self.surface_set {
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Load(load_proofs) => load_proofs
                .get(usize::from(transfer_index))
                .and_then(Option::as_ref)
                .ok_or_else(|| DolrusError::new("gba machine direct-safe ARM block-transfer load plan was missing a cached load proof")),
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Store(_) => Err(DolrusError::new(
                "gba machine direct-safe ARM block-transfer store plan was asked for a load proof",
            )),
        }
    }

    pub(super) fn store_surface_for_transfer(
        &self,
        transfer_index: u8,
    ) -> Result<GbaMemoryMapDirectSafeStoreSurface, DolrusError> {
        match &self.surface_set {
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Load(_) => Err(DolrusError::new(
                "gba machine direct-safe ARM block-transfer load plan was asked for a store surface",
            )),
            GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet::Store(store_surfaces) => store_surfaces
                .get(usize::from(transfer_index))
                .copied()
                .flatten()
                .ok_or_else(|| DolrusError::new("gba machine direct-safe ARM block-transfer store plan was missing a cached store surface")),
        }
    }

    pub(super) fn trusted_transfer_address(
        &self,
        transfer_index: u8,
    ) -> u32 {
        trusted_block_transfer_word_address(self.start_address, transfer_index)
    }
}

impl<const REGISTER_COUNT: usize> GbaMachineArm7tdmiDirectSafeBlockTransferSurfaceSet<REGISTER_COUNT> {
    const fn effect_kind(&self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind {
        match self {
            Self::Load(_) => GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Load,
            Self::Store(_) => GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store,
        }
    }

    const fn is_load(&self) -> bool {
        matches!(self, Self::Load(_))
    }
}

impl GbaMachineArm7tdmiSafeIoThumbBlockStorePlan {
    pub(super) fn trusted_transfer_address(
        &self,
        transfer_index: u8,
    ) -> u32 {
        trusted_thumb_block_transfer_word_address(self.start_address, transfer_index)
    }

    pub(super) const fn requires_post_instruction_dma_service(&self) -> bool {
        self.requires_post_instruction_dma_service
    }

    pub(super) const fn effect(&self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbBlockDataTransfer,
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store,
            self.start_address,
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::new(safe_io_thumb_register_mask(self.base_writeback.register_index), false),
            self.base_writeback.register_index,
            safe_io_thumb_register_mask(self.base_writeback.register_index) | safe_io_thumb_register_mask(ARM_PROGRAM_COUNTER_REGISTER_INDEX),
        )
    }
}

impl GbaMachineArm7tdmiSafeIoThumbStorePlan {
    pub(super) const fn requires_post_instruction_dma_service(&self) -> bool {
        self.requires_post_instruction_dma_service
    }

    pub(super) const fn memory_plan_kind(&self) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
        self.memory_plan_kind
    }

    pub(super) const fn effect(&self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            self.memory_plan_kind(),
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store,
            self.address,
            self.access_width,
            self.dependencies,
            self.data_register_index,
            safe_io_thumb_register_mask(ARM_PROGRAM_COUNTER_REGISTER_INDEX),
        )
    }
}

impl GbaMachineArm7tdmiSafeIoArmHalfwordStorePlan {
    pub(super) const fn memory_plan_kind(&self) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
        self.memory_plan_kind
    }

    pub(super) const fn requires_runtime_flush_after_store(&self) -> bool {
        self.requires_runtime_flush_after_store
    }

    pub(super) const fn effect(&self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        let base_writeback_mask = match self.base_writeback {
            Some(base_writeback) => safe_io_arm_register_mask(base_writeback.register_index),
            None => 0,
        };
        GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            self.memory_plan_kind(),
            GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store,
            self.address,
            Arm7tdmiMemoryAccessWidth::Halfword,
            self.dependencies,
            self.source_register_index,
            safe_io_arm_register_mask(ARM_PROGRAM_COUNTER_REGISTER_INDEX) | base_writeback_mask,
        )
    }
}

const fn direct_safe_thumb_block_transfer_register_mask(register_index: usize) -> u16 {
    if register_index < u16::BITS as usize { 1u16 << register_index } else { 0 }
}

const fn direct_safe_block_transfer_register_mask(register_index: usize) -> u16 {
    if register_index < u16::BITS as usize { 1u16 << register_index } else { 0 }
}

pub(super) const fn safe_io_thumb_register_mask(register_index: usize) -> u16 {
    if register_index < u16::BITS as usize { 1u16 << register_index } else { 0 }
}

pub(super) const fn safe_io_arm_register_mask(register_index: usize) -> u16 {
    if register_index < u16::BITS as usize { 1u16 << register_index } else { 0 }
}
