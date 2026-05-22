#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedExecutionExitKind {
    #[default]
    Unknown,
    StaticFallthrough,
    StaticBranch,
}
