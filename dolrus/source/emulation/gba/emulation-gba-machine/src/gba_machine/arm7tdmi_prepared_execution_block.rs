#![allow(dead_code)]

use emulation_arm_core::ArmExecutionMode;

use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedExecutionBlock {
    entry_pc: u32,
    entry_mode: ArmExecutionMode,
    instruction_count: u16,
    cycle_envelope: GbaMachineArm7tdmiPreparedExecutionBlockCycleEnvelope,
    register_read_mask: GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask,
    register_write_mask: GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask,
    memory_footprint: GbaMachineArm7tdmiPreparedExecutionBlockMemoryFootprint,
    first_barrier: GbaMachineArm7tdmiPreparedExecutionBlockBarrier,
    exit_kind: GbaMachineArm7tdmiPreparedExecutionBlockExitKind,
    fallback_condition: GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition,
}

impl Default for GbaMachineArm7tdmiPreparedExecutionBlock {
    fn default() -> Self {
        Self {
            entry_pc: 0,
            entry_mode: ArmExecutionMode::Arm,
            instruction_count: 0,
            cycle_envelope: GbaMachineArm7tdmiPreparedExecutionBlockCycleEnvelope::default(),
            register_read_mask: GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask::default(),
            register_write_mask: GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask::default(),
            memory_footprint: GbaMachineArm7tdmiPreparedExecutionBlockMemoryFootprint::default(),
            first_barrier: GbaMachineArm7tdmiPreparedExecutionBlockBarrier::default(),
            exit_kind: GbaMachineArm7tdmiPreparedExecutionBlockExitKind::default(),
            fallback_condition: GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition::default(),
        }
    }
}

impl GbaMachineArm7tdmiPreparedExecutionBlock {
    pub(crate) const fn new(
        entry_pc: u32,
        entry_mode: ArmExecutionMode,
        instruction_count: u16,
        cycle_envelope: GbaMachineArm7tdmiPreparedExecutionBlockCycleEnvelope,
        register_read_mask: GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask,
        register_write_mask: GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask,
        memory_footprint: GbaMachineArm7tdmiPreparedExecutionBlockMemoryFootprint,
        first_barrier: GbaMachineArm7tdmiPreparedExecutionBlockBarrier,
        exit_kind: GbaMachineArm7tdmiPreparedExecutionBlockExitKind,
        fallback_condition: GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition,
    ) -> Self {
        Self {
            entry_pc,
            entry_mode,
            instruction_count,
            cycle_envelope,
            register_read_mask,
            register_write_mask,
            memory_footprint,
            first_barrier,
            exit_kind,
            fallback_condition,
        }
    }

    pub(super) const fn from_static_entry_contract(
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        exit_kind: GbaMachineArm7tdmiPreparedExecutionBlockExitKind,
        fallback_condition: GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition,
    ) -> Self {
        Self::from_static_entry_contract_with_instruction_count(entry_contract, entry_contract.op_count(), exit_kind, fallback_condition)
    }

    pub(super) const fn from_static_entry_contract_with_instruction_count(
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        instruction_count: u16,
        exit_kind: GbaMachineArm7tdmiPreparedExecutionBlockExitKind,
        fallback_condition: GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition,
    ) -> Self {
        let descriptor_instruction_count = if instruction_count < entry_contract.op_count() {
            entry_contract.op_count()
        } else {
            instruction_count
        };
        Self::new(
            entry_contract.instruction_address(),
            entry_contract.execution_mode(),
            descriptor_instruction_count,
            GbaMachineArm7tdmiPreparedExecutionBlockCycleEnvelope::bounded_by(entry_contract.max_cycle_count()),
            GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask::empty(),
            GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask::empty(),
            GbaMachineArm7tdmiPreparedExecutionBlockMemoryFootprint::none(),
            GbaMachineArm7tdmiPreparedExecutionBlockBarrier::None,
            exit_kind,
            fallback_condition,
        )
    }

    pub(crate) const fn entry_pc(self) -> u32 {
        self.entry_pc
    }

    pub(crate) const fn entry_mode(self) -> ArmExecutionMode {
        self.entry_mode
    }

    pub(crate) const fn instruction_count(self) -> u16 {
        self.instruction_count
    }

    pub(crate) const fn cycle_envelope(self) -> GbaMachineArm7tdmiPreparedExecutionBlockCycleEnvelope {
        self.cycle_envelope
    }

    pub(crate) const fn register_read_mask(self) -> GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask {
        self.register_read_mask
    }

    pub(crate) const fn register_write_mask(self) -> GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask {
        self.register_write_mask
    }

    pub(crate) const fn memory_footprint(self) -> GbaMachineArm7tdmiPreparedExecutionBlockMemoryFootprint {
        self.memory_footprint
    }

    pub(crate) const fn first_barrier(self) -> GbaMachineArm7tdmiPreparedExecutionBlockBarrier {
        self.first_barrier
    }

    pub(crate) const fn exit_kind(self) -> GbaMachineArm7tdmiPreparedExecutionBlockExitKind {
        self.exit_kind
    }

    pub(crate) const fn fallback_condition(self) -> GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition {
        self.fallback_condition
    }

    pub(crate) const fn allows_executed_instruction_count(
        self,
        executed_instruction_count: u32,
    ) -> bool {
        executed_instruction_count <= self.instruction_count as u32
    }

    pub(crate) const fn requires_static_fallthrough_exit_validation(
        self,
        executed_instruction_count: u32,
        entry_op_count: u16,
    ) -> bool {
        match self.exit_kind {
            GbaMachineArm7tdmiPreparedExecutionBlockExitKind::StaticFallthrough => executed_instruction_count == entry_op_count as u32,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedExecutionBlockCycleEnvelope {
    min_cycle_count: u32,
    max_cycle_count: u32,
}

impl GbaMachineArm7tdmiPreparedExecutionBlockCycleEnvelope {
    pub(crate) const fn exact(cycle_count: u32) -> Self {
        Self {
            min_cycle_count: cycle_count,
            max_cycle_count: cycle_count,
        }
    }

    pub(crate) const fn bounded(
        min_cycle_count: u32,
        max_cycle_count: u32,
    ) -> Self {
        if max_cycle_count < min_cycle_count {
            return Self::exact(min_cycle_count);
        }

        Self {
            min_cycle_count,
            max_cycle_count,
        }
    }

    pub(crate) const fn bounded_by(max_cycle_count: u32) -> Self {
        Self {
            min_cycle_count: 0,
            max_cycle_count,
        }
    }

    pub(crate) const fn min_cycle_count(self) -> u32 {
        self.min_cycle_count
    }

    pub(crate) const fn max_cycle_count(self) -> u32 {
        self.max_cycle_count
    }

    pub(crate) const fn is_exact(self) -> bool {
        self.min_cycle_count == self.max_cycle_count
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask {
    bits: u16,
}

impl GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask {
    pub(crate) const fn new(bits: u16) -> Self {
        Self { bits }
    }

    pub(crate) const fn empty() -> Self {
        Self { bits: 0 }
    }

    pub(crate) const fn with_register(register_index: u8) -> Self {
        if register_index >= 16 {
            return Self::empty();
        }

        Self { bits: 1u16 << register_index }
    }

    pub(crate) const fn bits(self) -> u16 {
        self.bits
    }

    pub(crate) const fn contains(
        self,
        register_index: u8,
    ) -> bool {
        register_index < 16 && self.bits & (1u16 << register_index) != 0
    }

    pub(crate) const fn union(
        self,
        other: Self,
    ) -> Self {
        Self { bits: self.bits | other.bits }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedExecutionBlockMemoryFootprint {
    read_region_mask: u16,
    write_region_mask: u16,
    min_address: u32,
    max_address_exclusive: u32,
}

impl GbaMachineArm7tdmiPreparedExecutionBlockMemoryFootprint {
    pub(crate) const fn none() -> Self {
        Self {
            read_region_mask: 0,
            write_region_mask: 0,
            min_address: 0,
            max_address_exclusive: 0,
        }
    }

    pub(crate) const fn new(
        read_region_mask: u16,
        write_region_mask: u16,
        min_address: u32,
        max_address_exclusive: u32,
    ) -> Self {
        if max_address_exclusive <= min_address {
            return Self::none();
        }

        Self {
            read_region_mask,
            write_region_mask,
            min_address,
            max_address_exclusive,
        }
    }

    pub(crate) const fn read_region_mask(self) -> u16 {
        self.read_region_mask
    }

    pub(crate) const fn write_region_mask(self) -> u16 {
        self.write_region_mask
    }

    pub(crate) const fn min_address(self) -> u32 {
        self.min_address
    }

    pub(crate) const fn max_address_exclusive(self) -> u32 {
        self.max_address_exclusive
    }

    pub(crate) const fn has_memory_effect(self) -> bool {
        self.read_region_mask != 0 || self.write_region_mask != 0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedExecutionBlockBarrier {
    #[default]
    None,
    SchedulerDeadline,
    OrderingBoundary,
    WritableCode,
    MemoryMappedIo,
    HardwareObservableEffect,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedExecutionBlockExitKind {
    #[default]
    Unknown,
    StaticFallthrough,
    StaticBranch,
    RuntimeComputed,
    Exception,
    HardwareBoundary,
    Fallback,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition {
    #[default]
    None,
    GuardFailed,
    SchedulerDeadline,
    OrderingBarrier,
    UnsupportedInstruction,
    WritableCodeChanged,
    HardwareObservableEffect,
    RuntimeComputedProgramCounter,
    InterruptPending,
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;

    use super::{
        GbaMachineArm7tdmiPreparedExecutionBlock, GbaMachineArm7tdmiPreparedExecutionBlockBarrier, GbaMachineArm7tdmiPreparedExecutionBlockCycleEnvelope,
        GbaMachineArm7tdmiPreparedExecutionBlockExitKind, GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition,
        GbaMachineArm7tdmiPreparedExecutionBlockMemoryFootprint, GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask,
    };
    use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;

    #[test]
    fn execution_block_descriptor_keeps_core_contract_fields_compact() {
        let read_mask = GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask::with_register(0)
            .union(GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask::with_register(15));
        let write_mask = GbaMachineArm7tdmiPreparedExecutionBlockRegisterMask::new(0b110);
        let memory_footprint = GbaMachineArm7tdmiPreparedExecutionBlockMemoryFootprint::new(0b0010, 0b0100, 0x0200_0000, 0x0200_0020);
        let cycle_envelope = GbaMachineArm7tdmiPreparedExecutionBlockCycleEnvelope::bounded(8, 13);

        let block = GbaMachineArm7tdmiPreparedExecutionBlock::new(
            0x0800_0100,
            ArmExecutionMode::Thumb,
            4,
            cycle_envelope,
            read_mask,
            write_mask,
            memory_footprint,
            GbaMachineArm7tdmiPreparedExecutionBlockBarrier::MemoryMappedIo,
            GbaMachineArm7tdmiPreparedExecutionBlockExitKind::HardwareBoundary,
            GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition::GuardFailed,
        );

        assert_eq!(block.entry_pc(), 0x0800_0100);
        assert_eq!(block.entry_mode(), ArmExecutionMode::Thumb);
        assert_eq!(block.instruction_count(), 4);
        assert_eq!(block.cycle_envelope(), cycle_envelope);
        assert!(block.register_read_mask().contains(0));
        assert!(block.register_read_mask().contains(15));
        assert_eq!(block.register_write_mask().bits(), 0b110);
        assert_eq!(block.memory_footprint(), memory_footprint);
        assert_eq!(block.first_barrier(), GbaMachineArm7tdmiPreparedExecutionBlockBarrier::MemoryMappedIo);
        assert_eq!(block.exit_kind(), GbaMachineArm7tdmiPreparedExecutionBlockExitKind::HardwareBoundary);
        assert_eq!(
            block.fallback_condition(),
            GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition::GuardFailed
        );
        assert!(block.allows_executed_instruction_count(4));
        assert!(!block.allows_executed_instruction_count(5));
    }

    #[test]
    fn execution_block_descriptor_can_be_seeded_from_static_entry_contract() {
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0200, ArmExecutionMode::Arm, 17, 3, 0x0800_020C);

        let block = GbaMachineArm7tdmiPreparedExecutionBlock::from_static_entry_contract(
            entry_contract,
            GbaMachineArm7tdmiPreparedExecutionBlockExitKind::StaticFallthrough,
            GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition::None,
        );

        assert_eq!(block.entry_pc(), 0x0800_0200);
        assert_eq!(block.entry_mode(), ArmExecutionMode::Arm);
        assert_eq!(block.instruction_count(), 3);
        assert_eq!(block.cycle_envelope().min_cycle_count(), 0);
        assert_eq!(block.cycle_envelope().max_cycle_count(), 17);
        assert_eq!(block.first_barrier(), GbaMachineArm7tdmiPreparedExecutionBlockBarrier::None);
        assert_eq!(block.exit_kind(), GbaMachineArm7tdmiPreparedExecutionBlockExitKind::StaticFallthrough);
        assert_eq!(block.fallback_condition(), GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition::None);
    }

    #[test]
    fn static_fallthrough_descriptor_requires_exit_validation_only_after_complete_body() {
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0000, ArmExecutionMode::Thumb, 8, 2, 0x0800_0008);
        let fallthrough_block = GbaMachineArm7tdmiPreparedExecutionBlock::from_static_entry_contract(
            entry_contract,
            GbaMachineArm7tdmiPreparedExecutionBlockExitKind::StaticFallthrough,
            GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition::None,
        );
        let branch_block = GbaMachineArm7tdmiPreparedExecutionBlock::from_static_entry_contract(
            entry_contract,
            GbaMachineArm7tdmiPreparedExecutionBlockExitKind::StaticBranch,
            GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition::None,
        );

        assert!(!fallthrough_block.requires_static_fallthrough_exit_validation(1, entry_contract.op_count()));
        assert!(fallthrough_block.requires_static_fallthrough_exit_validation(2, entry_contract.op_count()));
        assert!(!branch_block.requires_static_fallthrough_exit_validation(2, entry_contract.op_count()));
        assert!(!branch_block.requires_static_fallthrough_exit_validation(3, entry_contract.op_count()));
    }

    #[test]
    fn cycle_envelope_clamps_invalid_range_to_exact_minimum() {
        let envelope = GbaMachineArm7tdmiPreparedExecutionBlockCycleEnvelope::bounded(7, 3);

        assert!(envelope.is_exact());
        assert_eq!(envelope.min_cycle_count(), 7);
        assert_eq!(envelope.max_cycle_count(), 7);
    }

    #[test]
    fn memory_footprint_rejects_empty_ranges() {
        let footprint = GbaMachineArm7tdmiPreparedExecutionBlockMemoryFootprint::new(1, 2, 0x0200_0000, 0x0200_0000);

        assert_eq!(footprint, GbaMachineArm7tdmiPreparedExecutionBlockMemoryFootprint::none());
        assert!(!footprint.has_memory_effect());
    }
}
