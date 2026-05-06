use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmHalfwordSignedDataTransferOffset, Arm7tdmiArmHalfwordSignedDataTransferOpcode, Arm7tdmiArmSingleDataTransferOffset,
    Arm7tdmiArmSingleDataTransferOpcode, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbLoadStoreOpcode, Arm7tdmiThumbLoadStoreOperation,
    decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode, decode_arm7tdmi_arm_single_data_transfer_opcode, decode_arm7tdmi_thumb_load_store_opcode,
};
use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;
#[cfg(test)]
use emulation_arm_core::ArmExecutionMode;
use emulation_arm_interpreter::{
    ArmShiftAmount, ArmShiftType, ArmShiftedRegisterOperandSpec, evaluate_arm_shifted_register_operand, should_execute_arm_opcode,
};
use emulation_gba_io::{GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_VCOUNT_OFFSET};
use emulation_gba_memory::{GbaMemoryMapDirectSafeLoadSurface, GbaMemoryMapDirectSafeStoreSurface};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailCursor;
use super::arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind;
use super::arm7tdmi_decode_cache::CachedDecodedInstruction;
#[cfg(test)]
use super::arm7tdmi_execution_region_facts::GbaMachineDirectSafeRegionFacts;
use super::arm7tdmi_execution_region_facts::{GbaMachineDirectSafeLoadProof, GbaMachineDirectSafeStoreProof};

const THUMB_LITERAL_LOAD_BASE_ADDRESS_MASK: u32 = 0xFFFF_FFFC;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDirectSafeBlockMemoryPlan {
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    base_writeback: Option<GbaMachineArm7tdmiDirectSafeBaseWriteback>,
    dependencies: GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies,
    destination_register_index: usize,
    surface: GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDirectSafeBaseWriteback {
    register_index: usize,
    value: u32,
}

impl GbaMachineArm7tdmiDirectSafeBaseWriteback {
    const fn new(
        register_index: usize,
        value: u32,
    ) -> Self {
        Self { register_index, value }
    }

    pub(super) const fn register_index(self) -> usize {
        self.register_index
    }

    pub(super) const fn value(self) -> u32 {
        self.value
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface {
    Load(GbaMachineDirectSafeLoadProof),
    Store(GbaMachineDirectSafeStoreProof),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind {
    Load,
    Store,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    effect_kind: GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    dependencies: GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies,
    destination_register_index: usize,
    written_register_mask: u16,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies {
    address_register_mask: u16,
    address_depends_on_status: bool,
}

impl GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies {
    pub(super) const fn new(
        address_register_mask: u16,
        address_depends_on_status: bool,
    ) -> Self {
        Self {
            address_register_mask,
            address_depends_on_status,
        }
    }

    const fn single_register(register_index: usize) -> Self {
        Self::new(direct_safe_memory_plan_register_mask(register_index), false)
    }

    const fn two_registers(
        first_register_index: usize,
        second_register_index: usize,
    ) -> Self {
        Self::new(
            direct_safe_memory_plan_register_mask(first_register_index) | direct_safe_memory_plan_register_mask(second_register_index),
            false,
        )
    }

    const fn from_arm_shifted_register_offset(
        base_register_index: usize,
        offset_operand_spec: ArmShiftedRegisterOperandSpec,
    ) -> Self {
        Self::new(
            direct_safe_memory_plan_register_mask(base_register_index) | arm_shifted_register_operand_register_mask(offset_operand_spec),
            arm_shifted_register_operand_depends_on_status(offset_operand_spec),
        )
    }

    pub(super) const fn address_register_mask(self) -> u16 {
        self.address_register_mask
    }

    pub(super) const fn address_depends_on_status(self) -> bool {
        self.address_depends_on_status
    }
}

impl GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
    pub(super) const fn new(
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        effect_kind: GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        dependencies: GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies,
        destination_register_index: usize,
        written_register_mask: u16,
    ) -> Self {
        Self {
            memory_plan_kind,
            effect_kind,
            address,
            access_width,
            dependencies,
            destination_register_index,
            written_register_mask,
        }
    }

    #[cfg(test)]
    pub(super) const fn memory_plan_kind(self) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
        self.memory_plan_kind
    }

    pub(super) const fn effect_kind(self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind {
        self.effect_kind
    }

    pub(super) const fn address_register_mask(self) -> u16 {
        self.dependencies.address_register_mask()
    }

    pub(super) const fn address_depends_on_status(self) -> bool {
        self.dependencies.address_depends_on_status()
    }

    pub(super) const fn written_register_mask(self) -> u16 {
        self.written_register_mask
    }

    pub(super) const fn address(self) -> u32 {
        self.address
    }

    pub(super) const fn access_width(self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    #[cfg(test)]
    pub(super) const fn destination_register_index(self) -> usize {
        self.destination_register_index
    }
}

impl GbaMachineArm7tdmiDirectSafeBlockMemoryPlan {
    fn new_load(
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        dependencies: GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies,
        destination_register_index: usize,
        proof: GbaMachineDirectSafeLoadProof,
    ) -> Self {
        Self::new_load_with_base_writeback(memory_plan_kind, address, access_width, dependencies, destination_register_index, proof, None)
    }

    fn new_load_with_base_writeback(
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        dependencies: GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies,
        destination_register_index: usize,
        proof: GbaMachineDirectSafeLoadProof,
        base_writeback: Option<GbaMachineArm7tdmiDirectSafeBaseWriteback>,
    ) -> Self {
        debug_assert_eq!(proof.address(), address);
        debug_assert_eq!(proof.access_width(), access_width);
        Self {
            memory_plan_kind,
            address,
            access_width,
            base_writeback,
            dependencies,
            destination_register_index,
            surface: GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(proof),
        }
    }

    fn new_store(
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        dependencies: GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies,
        destination_register_index: usize,
        proof: GbaMachineDirectSafeStoreProof,
    ) -> Self {
        Self::new_store_with_base_writeback(memory_plan_kind, address, access_width, dependencies, destination_register_index, proof, None)
    }

    fn new_store_with_base_writeback(
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        dependencies: GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies,
        destination_register_index: usize,
        proof: GbaMachineDirectSafeStoreProof,
        base_writeback: Option<GbaMachineArm7tdmiDirectSafeBaseWriteback>,
    ) -> Self {
        debug_assert_eq!(proof.address(), address);
        debug_assert_eq!(proof.access_width(), access_width);
        Self {
            memory_plan_kind,
            address,
            access_width,
            base_writeback,
            dependencies,
            destination_register_index,
            surface: GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(proof),
        }
    }

    pub(super) const fn memory_plan_kind(self) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
        self.memory_plan_kind
    }

    pub(super) const fn address(self) -> u32 {
        self.address
    }

    pub(super) const fn access_width(self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    pub(super) const fn destination_register_index(self) -> usize {
        self.destination_register_index
    }

    pub(super) const fn base_writeback(self) -> Option<GbaMachineArm7tdmiDirectSafeBaseWriteback> {
        self.base_writeback
    }

    pub(super) const fn effect(self) -> GbaMachineArm7tdmiDirectSafeBlockMemoryEffect {
        let base_writeback_mask = match self.base_writeback {
            Some(base_writeback) => direct_safe_memory_plan_register_mask(base_writeback.register_index),
            None => 0,
        };
        let (effect_kind, written_register_mask) = match self.surface {
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(_) => (
                GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Load,
                direct_safe_memory_plan_register_mask(self.destination_register_index)
                    | direct_safe_memory_plan_register_mask(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                    | base_writeback_mask,
            ),
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(_) => (
                GbaMachineArm7tdmiDirectSafeBlockMemoryEffectKind::Store,
                direct_safe_memory_plan_register_mask(ARM_PROGRAM_COUNTER_REGISTER_INDEX) | base_writeback_mask,
            ),
        };
        GbaMachineArm7tdmiDirectSafeBlockMemoryEffect::new(
            self.memory_plan_kind,
            effect_kind,
            self.address,
            self.access_width,
            self.dependencies,
            self.destination_register_index,
            written_register_mask,
        )
    }

    pub(super) const fn load_surface(self) -> Option<GbaMemoryMapDirectSafeLoadSurface> {
        match self.surface {
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(proof) => Some(proof.load_surface()),
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(_) => None,
        }
    }

    pub(super) const fn requires_runtime_flush_after_read(self) -> bool {
        matches!(
            self.load_surface(),
            Some(GbaMemoryMapDirectSafeLoadSurface::IoDispstatHalfword | GbaMemoryMapDirectSafeLoadSurface::IoVcountHalfword)
        ) || matches!(
            self.load_surface(),
            Some(GbaMemoryMapDirectSafeLoadSurface::IoByte { local_address })
                if direct_safe_io_byte_read_requires_runtime_flush_after_read(local_address)
        )
    }

    #[cfg(test)]
    pub(super) const fn load_region_facts(self) -> Option<GbaMachineDirectSafeRegionFacts> {
        match self.surface {
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(proof) => Some(proof.facts()),
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(_) => None,
        }
    }

    pub(super) const fn store_surface(self) -> Option<GbaMemoryMapDirectSafeStoreSurface> {
        match self.surface {
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(_) => None,
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(proof) => Some(proof.store_surface()),
        }
    }

    pub(super) fn proof_is_current(
        self,
        machine: &GbaMachine,
    ) -> Result<bool, DolrusError> {
        match self.surface {
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(proof) => machine.direct_safe_load_proof_is_current(proof),
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(proof) => machine.direct_safe_store_proof_is_current(proof),
        }
    }

    #[cfg(test)]
    pub(super) const fn store_region_facts(self) -> Option<GbaMachineDirectSafeRegionFacts> {
        match self.surface {
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Load(_) => None,
            GbaMachineArm7tdmiDirectSafeBlockMemoryPlanSurface::Store(proof) => Some(proof.facts()),
        }
    }
}

const fn direct_safe_io_byte_read_requires_runtime_flush_after_read(local_address: u16) -> bool {
    let aligned_local_address = local_address & !1;
    aligned_local_address == GBA_IO_REGISTER_DISPSTAT_OFFSET || aligned_local_address == GBA_IO_REGISTER_VCOUNT_OFFSET
}

impl GbaMachine {
    #[cfg(test)]
    pub(super) fn prove_direct_safe_arm7tdmi_block_memory_plan(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        if !self.active_block_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }

        self.prove_direct_safe_arm7tdmi_block_memory_plan_for_trusted_cursor(active_block_tail_cursor)
    }

    pub(super) fn prove_direct_safe_arm7tdmi_block_memory_plan_for_trusted_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        self.prove_direct_safe_arm7tdmi_block_memory_plan_for_kind_and_opcode(
            active_block_tail_cursor.memory_plan_kind(),
            active_block_tail_cursor.decoded_instruction().raw_opcode_bits,
        )
    }

    pub(super) fn prove_direct_safe_arm7tdmi_block_memory_plan_for_cached_instruction(
        &self,
        cached_decoded_instruction: CachedDecodedInstruction,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        self.prove_direct_safe_arm7tdmi_block_memory_plan_for_kind_and_opcode(
            GbaMachineArm7tdmiBlockMemoryPlanKind::from_cached_decoded_instruction(cached_decoded_instruction),
            cached_decoded_instruction.raw_opcode_bits,
        )
    }

    fn prove_direct_safe_arm7tdmi_block_memory_plan_for_kind_and_opcode(
        &self,
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        opcode_bits: u32,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        match memory_plan_kind {
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate => self.prove_direct_safe_arm_single_immediate_load_block_memory_plan(opcode_bits),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset => {
                self.prove_direct_safe_arm_single_register_offset_load_block_memory_plan(opcode_bits)
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate => self.prove_direct_safe_arm_single_immediate_store_block_memory_plan(opcode_bits),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset => {
                self.prove_direct_safe_arm_single_register_offset_store_block_memory_plan(opcode_bits)
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset => {
                self.prove_direct_safe_arm_halfword_signed_load_block_memory_plan(opcode_bits)
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset => {
                self.prove_direct_safe_arm_halfword_store_block_memory_plan(opcode_bits)
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad => self.prove_direct_safe_thumb_literal_load_block_memory_plan(opcode_bits),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset => {
                self.prove_direct_safe_thumb_immediate_offset_load_block_memory_plan(opcode_bits)
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset => self.prove_direct_safe_thumb_register_offset_load_block_memory_plan(opcode_bits),
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset => {
                self.prove_direct_safe_thumb_immediate_offset_store_block_memory_plan(opcode_bits)
            }
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset => {
                self.prove_direct_safe_thumb_register_offset_store_block_memory_plan(opcode_bits)
            }
            _ => Ok(None),
        }
    }

    fn prove_direct_safe_arm_single_immediate_load_block_memory_plan(
        &self,
        opcode_bits: u32,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        if !should_execute_arm_opcode(opcode_bits, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(None);
        }

        let Some(Arm7tdmiArmSingleDataTransferOpcode::Load {
            base_register_index,
            destination_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset),
        }) = decode_arm7tdmi_arm_single_data_transfer_opcode(opcode_bits)
        else {
            return Ok(None);
        };

        if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
            || (writeback && (base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX || base_register_index == destination_register_index))
        {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let indexed_address = direct_safe_arm_single_data_transfer_indexed_address(base_address, immediate_offset, add_offset);
        let load_address = if pre_index { indexed_address } else { base_address };
        if load_address != access_width.aligned_address(load_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_load_region(load_address, access_width)? else {
            return Ok(None);
        };

        let base_writeback = writeback.then(|| GbaMachineArm7tdmiDirectSafeBaseWriteback::new(base_register_index, indexed_address));

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_load_with_base_writeback(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate,
            load_address,
            access_width,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::single_register(base_register_index),
            destination_register_index,
            proof,
            base_writeback,
        )))
    }

    fn prove_direct_safe_arm_single_register_offset_load_block_memory_plan(
        &self,
        opcode_bits: u32,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        if !should_execute_arm_opcode(opcode_bits, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(None);
        }

        let Some(Arm7tdmiArmSingleDataTransferOpcode::Load {
            base_register_index,
            destination_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset: Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec),
        }) = decode_arm7tdmi_arm_single_data_transfer_opcode(opcode_bits)
        else {
            return Ok(None);
        };

        if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
            || base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
            || (writeback && base_register_index == destination_register_index)
        {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let offset_value = evaluate_arm_shifted_register_operand(&self.arm7tdmi_register_file, offset_operand_spec)?.value;
        let indexed_address = direct_safe_arm_single_data_transfer_indexed_address(base_address, offset_value, add_offset);
        let load_address = if pre_index { indexed_address } else { base_address };
        if load_address != access_width.aligned_address(load_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_load_region(load_address, access_width)? else {
            return Ok(None);
        };
        let base_writeback = writeback.then(|| GbaMachineArm7tdmiDirectSafeBaseWriteback::new(base_register_index, indexed_address));

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_load_with_base_writeback(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset,
            load_address,
            access_width,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::from_arm_shifted_register_offset(base_register_index, offset_operand_spec),
            destination_register_index,
            proof,
            base_writeback,
        )))
    }

    fn prove_direct_safe_arm_single_immediate_store_block_memory_plan(
        &self,
        opcode_bits: u32,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        if !should_execute_arm_opcode(opcode_bits, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(None);
        }

        let Some(Arm7tdmiArmSingleDataTransferOpcode::Store {
            base_register_index,
            source_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset),
        }) = decode_arm7tdmi_arm_single_data_transfer_opcode(opcode_bits)
        else {
            return Ok(None);
        };

        if base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let indexed_address = direct_safe_arm_single_data_transfer_indexed_address(base_address, immediate_offset, add_offset);
        let store_address = if pre_index { indexed_address } else { base_address };
        if store_address != access_width.aligned_address(store_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_store_region(store_address, access_width)? else {
            return Ok(None);
        };

        let base_writeback = writeback.then(|| GbaMachineArm7tdmiDirectSafeBaseWriteback::new(base_register_index, indexed_address));

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_store_with_base_writeback(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate,
            store_address,
            access_width,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::single_register(base_register_index),
            source_register_index,
            proof,
            base_writeback,
        )))
    }

    fn prove_direct_safe_arm_single_register_offset_store_block_memory_plan(
        &self,
        opcode_bits: u32,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        if !should_execute_arm_opcode(opcode_bits, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(None);
        }

        let Some(Arm7tdmiArmSingleDataTransferOpcode::Store {
            base_register_index,
            source_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset: Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec),
        }) = decode_arm7tdmi_arm_single_data_transfer_opcode(opcode_bits)
        else {
            return Ok(None);
        };

        if base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let offset_value = evaluate_arm_shifted_register_operand(&self.arm7tdmi_register_file, offset_operand_spec)?.value;
        let indexed_address = direct_safe_arm_single_data_transfer_indexed_address(base_address, offset_value, add_offset);
        let store_address = if pre_index { indexed_address } else { base_address };
        if store_address != access_width.aligned_address(store_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_store_region(store_address, access_width)? else {
            return Ok(None);
        };
        let base_writeback = writeback.then(|| GbaMachineArm7tdmiDirectSafeBaseWriteback::new(base_register_index, indexed_address));

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_store_with_base_writeback(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset,
            store_address,
            access_width,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::from_arm_shifted_register_offset(base_register_index, offset_operand_spec),
            source_register_index,
            proof,
            base_writeback,
        )))
    }

    fn prove_direct_safe_arm_halfword_signed_load_block_memory_plan(
        &self,
        opcode_bits: u32,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        if !should_execute_arm_opcode(opcode_bits, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(None);
        }

        let Some((base_register_index, destination_register_index, add_offset, pre_index, writeback, offset, access_width)) =
            direct_safe_arm_halfword_signed_load_shape(opcode_bits)
        else {
            return Ok(None);
        };
        if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
            || (writeback && (base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX || base_register_index == destination_register_index))
        {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let offset_value = match offset {
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset) => immediate_offset,
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index) => self
                .arm7tdmi_register_file
                .read_register(offset_register_index)?,
        };
        let indexed_address = if add_offset {
            base_address.wrapping_add(offset_value)
        } else {
            base_address.wrapping_sub(offset_value)
        };
        let load_address = if pre_index { indexed_address } else { base_address };
        if load_address != access_width.aligned_address(load_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_load_region(load_address, access_width)? else {
            return Ok(None);
        };
        let (memory_plan_kind, dependencies) = match offset {
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_) => (
                GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate,
                GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::single_register(base_register_index),
            ),
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index) => (
                GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset,
                GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::two_registers(base_register_index, offset_register_index),
            ),
        };
        let base_writeback = writeback.then(|| GbaMachineArm7tdmiDirectSafeBaseWriteback::new(base_register_index, indexed_address));

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_load_with_base_writeback(
            memory_plan_kind,
            load_address,
            access_width,
            dependencies,
            destination_register_index,
            proof,
            base_writeback,
        )))
    }

    fn prove_direct_safe_arm_halfword_store_block_memory_plan(
        &self,
        opcode_bits: u32,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        if !should_execute_arm_opcode(opcode_bits, self.arm7tdmi_register_file.program_status_register()) {
            return Ok(None);
        }

        let Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            source_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        }) = decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits)
        else {
            return Ok(None);
        };
        if writeback && base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let offset_value = match offset {
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset) => immediate_offset,
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index) => self
                .arm7tdmi_register_file
                .read_register(offset_register_index)?,
        };
        let indexed_address = if add_offset {
            base_address.wrapping_add(offset_value)
        } else {
            base_address.wrapping_sub(offset_value)
        };
        let store_address = if pre_index { indexed_address } else { base_address };
        if store_address != Arm7tdmiMemoryAccessWidth::Halfword.aligned_address(store_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_store_region(store_address, Arm7tdmiMemoryAccessWidth::Halfword)? else {
            return Ok(None);
        };
        let (memory_plan_kind, dependencies) = match offset {
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(_) => (
                GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate,
                GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::single_register(base_register_index),
            ),
            Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index) => (
                GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset,
                GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::two_registers(base_register_index, offset_register_index),
            ),
        };
        let base_writeback = writeback.then(|| GbaMachineArm7tdmiDirectSafeBaseWriteback::new(base_register_index, indexed_address));

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_store_with_base_writeback(
            memory_plan_kind,
            store_address,
            Arm7tdmiMemoryAccessWidth::Halfword,
            dependencies,
            source_register_index,
            proof,
            base_writeback,
        )))
    }

    fn prove_direct_safe_thumb_literal_load_block_memory_plan(
        &self,
        opcode_bits: u32,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad {
            destination_register_index,
            immediate_offset,
        }) = decode_arm7tdmi_thumb_load_store_opcode(opcode_bits as u16)
        else {
            return Ok(None);
        };

        let program_counter_value = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        let load_address = (program_counter_value & THUMB_LITERAL_LOAD_BASE_ADDRESS_MASK).wrapping_add(immediate_offset);
        let Some(proof) = self.prove_direct_safe_load_region(load_address, Arm7tdmiMemoryAccessWidth::Word)? else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_load(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad,
            Arm7tdmiMemoryAccessWidth::Word.aligned_address(load_address),
            Arm7tdmiMemoryAccessWidth::Word,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::single_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX),
            destination_register_index,
            proof,
        )))
    }

    fn prove_direct_safe_thumb_immediate_offset_load_block_memory_plan(
        &self,
        opcode_bits: u32,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            base_register_index,
            data_register_index,
            immediate_offset,
            operation,
        }) = decode_arm7tdmi_thumb_load_store_opcode(opcode_bits as u16)
        else {
            return Ok(None);
        };
        let access_width = match operation {
            Arm7tdmiThumbLoadStoreOperation::LoadWord => Arm7tdmiMemoryAccessWidth::Word,
            Arm7tdmiThumbLoadStoreOperation::LoadByte => Arm7tdmiMemoryAccessWidth::Byte,
            Arm7tdmiThumbLoadStoreOperation::LoadHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
            Arm7tdmiThumbLoadStoreOperation::LoadSignedByte => Arm7tdmiMemoryAccessWidth::Byte,
            Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
            _ => return Ok(None),
        };

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let load_address = base_address.wrapping_add(immediate_offset);
        if load_address != access_width.aligned_address(load_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_load_region(load_address, access_width)? else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_load(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset,
            load_address,
            access_width,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::single_register(base_register_index),
            data_register_index,
            proof,
        )))
    }

    fn prove_direct_safe_thumb_register_offset_load_block_memory_plan(
        &self,
        opcode_bits: u32,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            base_register_index,
            offset_register_index,
            data_register_index,
            operation,
        }) = decode_arm7tdmi_thumb_load_store_opcode(opcode_bits as u16)
        else {
            return Ok(None);
        };
        let access_width = match operation {
            Arm7tdmiThumbLoadStoreOperation::LoadWord => Arm7tdmiMemoryAccessWidth::Word,
            Arm7tdmiThumbLoadStoreOperation::LoadByte => Arm7tdmiMemoryAccessWidth::Byte,
            Arm7tdmiThumbLoadStoreOperation::LoadHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
            Arm7tdmiThumbLoadStoreOperation::LoadSignedByte => Arm7tdmiMemoryAccessWidth::Byte,
            Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
            _ => return Ok(None),
        };

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let offset_value = self
            .arm7tdmi_register_file
            .read_register(offset_register_index)?;
        let load_address = base_address.wrapping_add(offset_value);
        if load_address != access_width.aligned_address(load_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_load_region(load_address, access_width)? else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_load(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset,
            load_address,
            access_width,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::two_registers(base_register_index, offset_register_index),
            data_register_index,
            proof,
        )))
    }

    fn prove_direct_safe_thumb_immediate_offset_store_block_memory_plan(
        &self,
        opcode_bits: u32,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            base_register_index,
            data_register_index,
            immediate_offset,
            operation,
        }) = decode_arm7tdmi_thumb_load_store_opcode(opcode_bits as u16)
        else {
            return Ok(None);
        };
        let access_width = match operation {
            Arm7tdmiThumbLoadStoreOperation::StoreWord => Arm7tdmiMemoryAccessWidth::Word,
            Arm7tdmiThumbLoadStoreOperation::StoreByte => Arm7tdmiMemoryAccessWidth::Byte,
            Arm7tdmiThumbLoadStoreOperation::StoreHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
            _ => return Ok(None),
        };

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let store_address = base_address.wrapping_add(immediate_offset);
        if store_address != access_width.aligned_address(store_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_store_region(store_address, access_width)? else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_store(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset,
            store_address,
            access_width,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::single_register(base_register_index),
            data_register_index,
            proof,
        )))
    }

    fn prove_direct_safe_thumb_register_offset_store_block_memory_plan(
        &self,
        opcode_bits: u32,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            base_register_index,
            offset_register_index,
            data_register_index,
            operation,
        }) = decode_arm7tdmi_thumb_load_store_opcode(opcode_bits as u16)
        else {
            return Ok(None);
        };
        let access_width = match operation {
            Arm7tdmiThumbLoadStoreOperation::StoreWord => Arm7tdmiMemoryAccessWidth::Word,
            Arm7tdmiThumbLoadStoreOperation::StoreByte => Arm7tdmiMemoryAccessWidth::Byte,
            Arm7tdmiThumbLoadStoreOperation::StoreHalfword => Arm7tdmiMemoryAccessWidth::Halfword,
            _ => return Ok(None),
        };

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let offset_value = self
            .arm7tdmi_register_file
            .read_register(offset_register_index)?;
        let store_address = base_address.wrapping_add(offset_value);
        if store_address != access_width.aligned_address(store_address) {
            return Ok(None);
        }

        let Some(proof) = self.prove_direct_safe_store_region(store_address, access_width)? else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new_store(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset,
            store_address,
            access_width,
            GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::two_registers(base_register_index, offset_register_index),
            data_register_index,
            proof,
        )))
    }

    #[cfg(test)]
    fn active_block_tail_cursor_matches_current_execution(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<bool, DolrusError> {
        let execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        if active_block_tail_cursor.execution_mode() != execution_mode {
            return Ok(false);
        }

        let program_counter_value = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        let current_instruction_address = match execution_mode {
            ArmExecutionMode::Arm => program_counter_value.wrapping_sub(Arm7tdmiMemoryAccessWidth::Word.byte_count().wrapping_mul(2)),
            ArmExecutionMode::Thumb => program_counter_value.wrapping_sub(Arm7tdmiMemoryAccessWidth::Halfword.byte_count().wrapping_mul(2)),
        };

        Ok(active_block_tail_cursor.instruction_address() == current_instruction_address)
    }

    #[cfg(test)]
    pub(super) fn prove_direct_safe_arm7tdmi_block_memory_plan_for_current_execution(
        &self
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let program_counter_value = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        let instruction_address = match execution_mode {
            ArmExecutionMode::Arm => program_counter_value.wrapping_sub(Arm7tdmiMemoryAccessWidth::Word.byte_count().wrapping_mul(2)),
            ArmExecutionMode::Thumb => program_counter_value.wrapping_sub(Arm7tdmiMemoryAccessWidth::Halfword.byte_count().wrapping_mul(2)),
        };

        let Some(active_block_tail_cursor) = self.active_arm7tdmi_block_tail_cursor_for_execution(execution_mode, instruction_address) else {
            return Ok(None);
        };

        self.prove_direct_safe_arm7tdmi_block_memory_plan(active_block_tail_cursor)
    }
}

const fn direct_safe_memory_plan_register_mask(register_index: usize) -> u16 {
    if register_index < u16::BITS as usize { 1u16 << register_index } else { 0 }
}

fn direct_safe_arm_single_data_transfer_indexed_address(
    base_address: u32,
    offset: u32,
    add_offset: bool,
) -> u32 {
    if add_offset {
        base_address.wrapping_add(offset)
    } else {
        base_address.wrapping_sub(offset)
    }
}

const fn arm_shifted_register_operand_register_mask(offset_operand_spec: ArmShiftedRegisterOperandSpec) -> u16 {
    let shift_register_mask = match offset_operand_spec.shift_amount {
        ArmShiftAmount::Immediate(_) => 0,
        ArmShiftAmount::Register(shift_register_index) => direct_safe_memory_plan_register_mask(shift_register_index),
    };
    direct_safe_memory_plan_register_mask(offset_operand_spec.source_register_index) | shift_register_mask
}

const fn arm_shifted_register_operand_depends_on_status(offset_operand_spec: ArmShiftedRegisterOperandSpec) -> bool {
    matches!(
        (offset_operand_spec.shift_type, offset_operand_spec.shift_amount),
        (ArmShiftType::RotateRight, ArmShiftAmount::Immediate(0))
    )
}

fn direct_safe_arm_halfword_signed_load_shape(
    opcode_bits: u32
) -> Option<(
    usize,
    usize,
    bool,
    bool,
    bool,
    Arm7tdmiArmHalfwordSignedDataTransferOffset,
    Arm7tdmiMemoryAccessWidth,
)> {
    match decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode_bits)? {
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        } => Some((
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
            Arm7tdmiMemoryAccessWidth::Halfword,
        )),
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        } => Some((
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
            Arm7tdmiMemoryAccessWidth::Byte,
        )),
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        } => Some((
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
            Arm7tdmiMemoryAccessWidth::Halfword,
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies, arm_shifted_register_operand_depends_on_status, arm_shifted_register_operand_register_mask,
    };
    use emulation_arm_interpreter::{ArmShiftAmount, ArmShiftType, ArmShiftedRegisterOperandSpec};

    #[test]
    fn direct_safe_memory_dependencies_track_address_registers() {
        let dependencies = GbaMachineArm7tdmiDirectSafeBlockMemoryDependencies::from_arm_shifted_register_offset(
            2,
            ArmShiftedRegisterOperandSpec {
                source_register_index: 3,
                shift_type: ArmShiftType::LogicalLeft,
                shift_amount: ArmShiftAmount::Register(4),
            },
        );

        assert_eq!(dependencies.address_register_mask(), (1 << 2) | (1 << 3) | (1 << 4));
        assert!(!dependencies.address_depends_on_status());
    }

    #[test]
    fn direct_safe_memory_dependencies_mark_rrx_status_dependency() {
        let offset_operand_spec = ArmShiftedRegisterOperandSpec {
            source_register_index: 3,
            shift_type: ArmShiftType::RotateRight,
            shift_amount: ArmShiftAmount::Immediate(0),
        };

        assert_eq!(arm_shifted_register_operand_register_mask(offset_operand_spec), 1 << 3);
        assert!(arm_shifted_register_operand_depends_on_status(offset_operand_spec));
    }
}
