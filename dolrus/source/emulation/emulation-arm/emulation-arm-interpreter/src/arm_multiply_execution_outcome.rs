#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArmMultiplyExecutionOutcome {
    ConditionFailed,
    RegisterWrite { register_index: usize },
    RegisterPairWrite { low_register_index: usize, high_register_index: usize },
    NoWrite,
}
