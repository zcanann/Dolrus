use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;

use crate::gba_machine::arm7tdmi_prepared_static_execution_block_trusted_exit::GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep {
    active_block_tail_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep {
    pub(super) fn new(
        active_block_tail_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep,
        trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    ) -> Self {
        Self {
            active_block_tail_run_step,
            trusted_static_exit,
        }
    }

    pub(super) const fn active_block_tail_run_step(&self) -> &GbaMachineArm7tdmiActiveBlockTailRunStep {
        &self.active_block_tail_run_step
    }

    pub(super) const fn trusted_static_exit(&self) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit> {
        self.trusted_static_exit
    }

    #[cfg(test)]
    pub(super) fn into_active_block_tail_run_step(self) -> GbaMachineArm7tdmiActiveBlockTailRunStep {
        self.active_block_tail_run_step
    }
}
