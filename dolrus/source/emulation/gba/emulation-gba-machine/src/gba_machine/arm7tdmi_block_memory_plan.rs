use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbLoadStoreOpcode, decode_arm7tdmi_thumb_load_store_opcode};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_memory::GbaMemoryMapDirectSafeLoadSurface;

use super::GbaMachine;
use super::arm7tdmi_block_store::{GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiBlockMemoryPlanKind};

const THUMB_LITERAL_LOAD_BASE_ADDRESS_MASK: u32 = 0xFFFF_FFFC;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDirectSafeBlockMemoryPlan {
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    surface: GbaMemoryMapDirectSafeLoadSurface,
}

impl GbaMachineArm7tdmiDirectSafeBlockMemoryPlan {
    const fn new(
        memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        surface: GbaMemoryMapDirectSafeLoadSurface,
    ) -> Self {
        Self {
            memory_plan_kind,
            address,
            access_width,
            surface,
        }
    }

    #[cfg(test)]
    pub(crate) const fn memory_plan_kind(self) -> GbaMachineArm7tdmiBlockMemoryPlanKind {
        self.memory_plan_kind
    }

    #[cfg(test)]
    pub(crate) const fn address(self) -> u32 {
        self.address
    }

    #[cfg(test)]
    pub(crate) const fn access_width(self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    #[cfg(test)]
    pub(crate) const fn surface(self) -> GbaMemoryMapDirectSafeLoadSurface {
        self.surface
    }
}

impl GbaMachine {
    pub(super) fn prove_direct_safe_arm7tdmi_block_memory_plan(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        if !self.active_block_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }

        match active_block_tail_cursor.memory_plan_kind() {
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad => self.prove_direct_safe_thumb_literal_load_block_memory_plan(active_block_tail_cursor),
            _ => Ok(None),
        }
    }

    fn prove_direct_safe_thumb_literal_load_block_memory_plan(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeBlockMemoryPlan>, DolrusError> {
        let Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { immediate_offset, .. }) =
            decode_arm7tdmi_thumb_load_store_opcode(active_block_tail_cursor.decoded_instruction().raw_opcode_bits as u16)
        else {
            return Ok(None);
        };

        let program_counter_value = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        let load_address = (program_counter_value & THUMB_LITERAL_LOAD_BASE_ADDRESS_MASK).wrapping_add(immediate_offset);
        let Some(surface) = self.memory_map.direct_safe_word_load_surface(load_address)? else {
            return Ok(None);
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeBlockMemoryPlan::new(
            GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad,
            Arm7tdmiMemoryAccessWidth::Word.aligned_address(load_address),
            Arm7tdmiMemoryAccessWidth::Word,
            surface,
        )))
    }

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
