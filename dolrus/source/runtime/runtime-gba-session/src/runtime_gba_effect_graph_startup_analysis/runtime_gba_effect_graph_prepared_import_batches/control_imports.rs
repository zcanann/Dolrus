use super::exit_contracts::static_prepared_terminal_branch_exit_contract;
use emulation_common_effect_graph_representations::{EffectGraphBlock, EffectGraphExecutableRegion};
use emulation_gba_machine::GbaMachineArm7tdmiPreparedControlEntryImport;

pub(super) fn static_prepared_control_entry_import_from_branch_only_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> Option<GbaMachineArm7tdmiPreparedControlEntryImport> {
    if block.has_memory_effect() || block.outgoing_edges().is_empty() || block.instruction_count() != 1 {
        return None;
    }
    let instruction_address = u32::try_from(block.start_address()).ok()?;
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    let exit_contract = static_prepared_terminal_branch_exit_contract(rom_region, block, instruction_address, execution_mode, 0, instruction_width)?;
    if !exit_contract.has_dynamic_exit() {
        return None;
    }
    Some(GbaMachineArm7tdmiPreparedControlEntryImport::new_terminal_branch(
        instruction_address,
        execution_mode,
        1,
        exit_contract,
    ))
}
