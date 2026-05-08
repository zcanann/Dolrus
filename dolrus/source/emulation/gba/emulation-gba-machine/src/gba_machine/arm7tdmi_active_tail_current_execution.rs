use common_errors::DolrusError;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailCursor;
use super::arm7tdmi_instruction_addressing::instruction_address_for_execution;

impl GbaMachine {
    pub(in crate::gba_machine) fn direct_safe_active_tail_cursor_matches_current_execution(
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

        let current_instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, execution_mode)?;
        Ok(active_block_tail_cursor.instruction_address() == current_instruction_address)
    }
}
