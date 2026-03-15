use common_errors::DolrusError;

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub fn execute_arm7tdmi_instruction_steps(
        &mut self,
        console_index: usize,
        instruction_step_count: usize,
    ) -> Result<(), DolrusError> {
        let machine = self.machine_mut(console_index)?;

        for _instruction_step_index in 0..instruction_step_count {
            machine.execute_next_arm7tdmi_instruction()?;
        }

        Ok(())
    }
}
