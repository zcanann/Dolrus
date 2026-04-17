mod broadway_branch_instructions;
mod broadway_condition_register_instructions;
mod broadway_decoder;
mod broadway_dispatch;
mod broadway_immediate_instructions;
mod broadway_logical_instructions;
mod broadway_memory_instructions;
mod broadway_special_purpose_register_instructions;

#[cfg(test)]
mod broadway_interpreter_entry_tests;

pub use broadway_dispatch::execute_broadway_instructions;
