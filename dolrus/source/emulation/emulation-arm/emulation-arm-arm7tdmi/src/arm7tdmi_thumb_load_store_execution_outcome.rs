#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiThumbLoadStoreExecutionOutcome {
    Store,
    LoadRegister { register_index: usize, value: u32 },
}
