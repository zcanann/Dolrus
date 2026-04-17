mod gekko_branch_instructions;
mod gekko_decoder;
mod gekko_dispatch;
mod gekko_immediate_instructions;
mod gekko_logical_instructions;
mod gekko_memory_instructions;

pub use gekko_dispatch::execute_gekko_instructions;
