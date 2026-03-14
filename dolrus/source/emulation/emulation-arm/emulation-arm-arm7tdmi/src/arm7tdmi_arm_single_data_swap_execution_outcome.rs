#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiArmSingleDataSwapExecutionOutcome {
    ConditionFailed,
    RegisterWrite { register_index: usize, value: u32 },
}
