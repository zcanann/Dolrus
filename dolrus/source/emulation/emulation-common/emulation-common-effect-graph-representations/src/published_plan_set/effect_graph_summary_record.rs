use crate::{
    EffectGraphDependencyRange, EffectGraphExecutableSpanLoweringClass, EffectGraphMemoryEffectKind, EffectGraphMemoryEffectLayout,
    EffectGraphMemoryEffectPattern, EffectInstructionSet,
};

use super::effect_graph_packed_address::{pack_optional_address, unpack_optional_address};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphSummaryStatus {
    #[default]
    Unknown,
    Valid,
    Poisoned,
}

impl EffectGraphSummaryStatus {
    pub const fn is_valid(self) -> bool {
        matches!(self, Self::Valid)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphSummaryRecord {
    entry_address: u64,
    end_address_exclusive: u64,
    instruction_set: EffectInstructionSet,
    instruction_count: u32,
    memory_effect_instruction_count: u32,
    has_memory_effect: bool,
    memory_effect_kind_mask: u8,
    memory_effect_register_mask: u16,
    memory_effect_pattern: EffectGraphMemoryEffectPattern,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    first_memory_effect_address_plus_one: u64,
    is_straight_line_optimizable_candidate: bool,
    generation: u64,
    status: EffectGraphSummaryStatus,
    dependency_range: EffectGraphDependencyRange,
}

impl EffectGraphSummaryRecord {
    pub const fn new(
        entry_address: u64,
        end_address_exclusive: u64,
        instruction_set: EffectInstructionSet,
        instruction_count: u32,
        has_memory_effect: bool,
        first_memory_effect_address: Option<u64>,
        is_straight_line_optimizable_candidate: bool,
        generation: u64,
        status: EffectGraphSummaryStatus,
        dependency_range: EffectGraphDependencyRange,
    ) -> Self {
        Self::new_with_memory_effect_kind_mask(
            entry_address,
            end_address_exclusive,
            instruction_set,
            instruction_count,
            if has_memory_effect { instruction_count } else { 0 },
            has_memory_effect,
            if has_memory_effect {
                EffectGraphMemoryEffectKind::BlockReadWrite.effect_mask()
            } else {
                0
            },
            0,
            if has_memory_effect {
                EffectGraphMemoryEffectPattern::GenericMemoryEffect
            } else {
                EffectGraphMemoryEffectPattern::None
            },
            EffectGraphMemoryEffectLayout::none(),
            first_memory_effect_address,
            is_straight_line_optimizable_candidate,
            generation,
            status,
            dependency_range,
        )
    }

    pub const fn new_with_memory_effect_kind_mask(
        entry_address: u64,
        end_address_exclusive: u64,
        instruction_set: EffectInstructionSet,
        instruction_count: u32,
        memory_effect_instruction_count: u32,
        has_memory_effect: bool,
        memory_effect_kind_mask: u8,
        memory_effect_register_mask: u16,
        memory_effect_pattern: EffectGraphMemoryEffectPattern,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        first_memory_effect_address: Option<u64>,
        is_straight_line_optimizable_candidate: bool,
        generation: u64,
        status: EffectGraphSummaryStatus,
        dependency_range: EffectGraphDependencyRange,
    ) -> Self {
        Self {
            entry_address,
            end_address_exclusive,
            instruction_set,
            instruction_count,
            memory_effect_instruction_count,
            has_memory_effect,
            memory_effect_kind_mask,
            memory_effect_register_mask,
            memory_effect_pattern,
            memory_effect_layout,
            first_memory_effect_address_plus_one: pack_optional_address(first_memory_effect_address),
            is_straight_line_optimizable_candidate,
            generation,
            status,
            dependency_range,
        }
    }

    pub const fn entry_address(self) -> u64 {
        self.entry_address
    }

    pub const fn end_address_exclusive(self) -> u64 {
        self.end_address_exclusive
    }

    pub const fn instruction_set(self) -> EffectInstructionSet {
        self.instruction_set
    }

    pub const fn instruction_count(self) -> u32 {
        self.instruction_count
    }

    pub const fn memory_effect_instruction_count(self) -> u32 {
        self.memory_effect_instruction_count
    }

    pub const fn has_memory_effect(self) -> bool {
        self.has_memory_effect
    }

    pub const fn memory_effect_kind_mask(self) -> u8 {
        self.memory_effect_kind_mask
    }

    pub const fn memory_effect_register_mask(self) -> u16 {
        self.memory_effect_register_mask
    }

    pub const fn memory_effect_pattern(self) -> EffectGraphMemoryEffectPattern {
        self.memory_effect_pattern
    }

    pub const fn memory_effect_layout(self) -> EffectGraphMemoryEffectLayout {
        self.memory_effect_layout
    }

    pub const fn has_read_memory_effect(self) -> bool {
        self.memory_effect_kind_mask & EffectGraphMemoryEffectKind::read_mask() != 0
    }

    pub const fn has_write_memory_effect(self) -> bool {
        self.memory_effect_kind_mask & EffectGraphMemoryEffectKind::write_mask() != 0
    }

    pub const fn has_block_memory_effect(self) -> bool {
        self.memory_effect_kind_mask & EffectGraphMemoryEffectKind::block_mask() != 0
    }

    pub const fn first_memory_effect_address(self) -> Option<u64> {
        unpack_optional_address(self.first_memory_effect_address_plus_one)
    }

    pub const fn is_straight_line_optimizable_candidate(self) -> bool {
        self.is_straight_line_optimizable_candidate
    }

    pub const fn executable_span_lowering_class(self) -> Option<EffectGraphExecutableSpanLoweringClass> {
        if !self.is_straight_line_optimizable_candidate && !self.is_single_direct_memory_effect_candidate() {
            return None;
        }
        if self.has_block_memory_effect() {
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineBlockMemoryEffect)
        } else if self.has_read_memory_effect() && self.has_write_memory_effect() {
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryReadWriteEffect)
        } else if self.has_write_memory_effect() {
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryWriteEffect)
        } else if self.has_read_memory_effect() {
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryReadEffect)
        } else if self.has_memory_effect {
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryEffect)
        } else {
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineRegisterOnly)
        }
    }

    const fn is_single_direct_memory_effect_candidate(self) -> bool {
        self.instruction_count == 1
            && self.memory_effect_instruction_count == 1
            && self.has_memory_effect
            && !self.has_block_memory_effect()
            && self.memory_effect_layout.is_known()
            && self.memory_effect_layout.transfer_count() == 1
            && self.memory_effect_layout.is_read_effect() != self.memory_effect_layout.is_write_effect()
    }

    pub const fn generation(self) -> u64 {
        self.generation
    }

    pub const fn status(self) -> EffectGraphSummaryStatus {
        self.status
    }

    pub const fn dependency_range(self) -> EffectGraphDependencyRange {
        self.dependency_range
    }

    pub const fn with_dependency_range(
        mut self,
        dependency_range: EffectGraphDependencyRange,
    ) -> Self {
        self.dependency_range = dependency_range;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_direct_memory_effect_summary_is_executable_without_straight_line_flag() {
        let summary = EffectGraphSummaryRecord::new_with_memory_effect_kind_mask(
            0x0800_0000,
            0x0800_0002,
            EffectInstructionSet::ARM7TDMI_THUMB,
            1,
            1,
            true,
            EffectGraphMemoryEffectKind::Read.effect_mask(),
            0,
            EffectGraphMemoryEffectPattern::GenericMemoryEffect,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            Some(0x0800_0000),
            false,
            1,
            EffectGraphSummaryStatus::Valid,
            EffectGraphDependencyRange::default(),
        );

        assert_eq!(
            summary.executable_span_lowering_class(),
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryReadEffect)
        );
    }
}
