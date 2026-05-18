use super::thumb_block_transfers::thumb_branch_exchange_opcode_can_import_as_indirect_exit;
use crate::runtime_gba_effect_graph_startup_analysis::runtime_gba_arm7tdmi_instruction_classification::{
    arm_opcode_bits_at_address, thumb_opcode_bits_at_address,
};
use emulation_common_effect_graph_representations::{EffectGraphBlock, EffectGraphEdgeKind, EffectGraphExecutableRegion, EffectGraphPreparedExitContract};

pub(super) fn static_prepared_memory_effect_exit_contract(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    op_count: u16,
    instruction_width: u64,
) -> EffectGraphPreparedExitContract {
    if let Some(exit_contract) =
        static_prepared_terminal_branch_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width)
    {
        return exit_contract;
    }
    EffectGraphPreparedExitContract::static_fallthrough(static_prepared_entry_fallthrough_program_counter(instruction_address, execution_mode, op_count))
}

pub(super) fn static_prepared_terminal_branch_exit_contract(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    op_count: u16,
    instruction_width: u64,
) -> Option<EffectGraphPreparedExitContract> {
    let pipeline_bias = u64::from(execution_mode.instruction_width_bytes()).checked_mul(2)?;
    let opcode_bits = match execution_mode {
        emulation_arm_core::ArmExecutionMode::Arm => {
            if instruction_width != 4 {
                return None;
            }
            arm_opcode_bits_at_address(
                rom_region,
                u64::from(instruction_address).checked_add(u64::from(op_count).checked_mul(instruction_width)?)?,
            )?
        }
        emulation_arm_core::ArmExecutionMode::Thumb => {
            if instruction_width != 2 {
                return None;
            }
            u32::from(thumb_opcode_bits_at_address(
                rom_region,
                u64::from(instruction_address).checked_add(u64::from(op_count).checked_mul(instruction_width)?)?,
            )?)
        }
    };
    if execution_mode == emulation_arm_core::ArmExecutionMode::Arm && !static_prepared_terminal_arm_branch_opcode_is_supported(opcode_bits) {
        return None;
    }
    let terminal_instruction_address = u64::from(instruction_address).checked_add(u64::from(op_count).checked_mul(instruction_width)?)?;
    let expected_fallthrough_address = terminal_instruction_address.checked_add(instruction_width)?;
    if block.end_address_exclusive() != expected_fallthrough_address {
        return None;
    }
    if execution_mode == emulation_arm_core::ArmExecutionMode::Thumb
        && thumb_branch_exchange_opcode_can_import_as_indirect_exit(opcode_bits as u16)
        && block
            .outgoing_edges()
            .iter()
            .any(|edge| matches!(edge.kind(), EffectGraphEdgeKind::IndirectBranch))
    {
        return Some(EffectGraphPreparedExitContract::indirect_branch(terminal_instruction_address, opcode_bits));
    }
    if let Some(taken_address) = block
        .outgoing_edges()
        .iter()
        .find(|edge| matches!(edge.kind(), EffectGraphEdgeKind::ConditionalBranch))
        .and_then(|edge| edge.target_address())
    {
        let fallthrough_address = block
            .outgoing_edges()
            .iter()
            .find(|edge| matches!(edge.kind(), EffectGraphEdgeKind::Fallthrough))
            .and_then(|edge| edge.target_address())?;
        if fallthrough_address != expected_fallthrough_address {
            return None;
        }
        return Some(EffectGraphPreparedExitContract::conditional_branch(
            terminal_instruction_address,
            opcode_bits,
            fallthrough_address.checked_add(pipeline_bias)?,
            taken_address.checked_add(pipeline_bias)?,
        ));
    }
    let taken_address = block
        .outgoing_edges()
        .iter()
        .find(|edge| matches!(edge.kind(), EffectGraphEdgeKind::Branch))
        .and_then(|edge| edge.target_address())?;
    Some(EffectGraphPreparedExitContract::unconditional_branch(
        terminal_instruction_address,
        opcode_bits,
        taken_address.checked_add(pipeline_bias)?,
    ))
}

pub(super) fn static_prepared_entry_fallthrough_program_counter(
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    op_count: u16,
) -> u64 {
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    u64::from(instruction_address).wrapping_add(
        u64::from(op_count)
            .saturating_add(2)
            .saturating_mul(instruction_width),
    )
}

const fn static_prepared_terminal_arm_branch_opcode_is_supported(opcode_bits: u32) -> bool {
    opcode_bits & 0x0E00_0000 == 0x0A00_0000 && opcode_bits & (1 << 24) == 0
}
