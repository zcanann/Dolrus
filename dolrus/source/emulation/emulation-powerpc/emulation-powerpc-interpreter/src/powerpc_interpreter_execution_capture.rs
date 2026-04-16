use crate::{PowerPcInterpreterRunOutcome, PowerPcMainRamReadCapture, PowerPcMainRamWriteCapture};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PowerPcInterpreterExecutionCapture {
    run_outcome: PowerPcInterpreterRunOutcome,
    main_ram_read_captures: Vec<PowerPcMainRamReadCapture>,
    main_ram_write_captures: Vec<PowerPcMainRamWriteCapture>,
}

impl PowerPcInterpreterExecutionCapture {
    pub fn new(
        run_outcome: PowerPcInterpreterRunOutcome,
        main_ram_read_captures: Vec<PowerPcMainRamReadCapture>,
        main_ram_write_captures: Vec<PowerPcMainRamWriteCapture>,
    ) -> Self {
        Self {
            run_outcome,
            main_ram_read_captures,
            main_ram_write_captures,
        }
    }

    pub const fn run_outcome(&self) -> PowerPcInterpreterRunOutcome {
        self.run_outcome
    }

    pub fn set_run_outcome(
        &mut self,
        run_outcome: PowerPcInterpreterRunOutcome,
    ) {
        self.run_outcome = run_outcome;
    }

    pub fn main_ram_read_captures(&self) -> &[PowerPcMainRamReadCapture] {
        &self.main_ram_read_captures
    }

    pub fn main_ram_write_captures(&self) -> &[PowerPcMainRamWriteCapture] {
        &self.main_ram_write_captures
    }
}
