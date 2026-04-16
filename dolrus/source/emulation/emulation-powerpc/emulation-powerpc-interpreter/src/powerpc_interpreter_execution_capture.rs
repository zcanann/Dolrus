use crate::{PowerPcInterpreterRunOutcome, PowerPcMainRamWriteCapture};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PowerPcInterpreterExecutionCapture {
    run_outcome: PowerPcInterpreterRunOutcome,
    main_ram_write_captures: Vec<PowerPcMainRamWriteCapture>,
}

impl PowerPcInterpreterExecutionCapture {
    pub fn new(
        run_outcome: PowerPcInterpreterRunOutcome,
        main_ram_write_captures: Vec<PowerPcMainRamWriteCapture>,
    ) -> Self {
        Self {
            run_outcome,
            main_ram_write_captures,
        }
    }

    pub const fn run_outcome(&self) -> PowerPcInterpreterRunOutcome {
        self.run_outcome
    }

    pub fn main_ram_write_captures(&self) -> &[PowerPcMainRamWriteCapture] {
        &self.main_ram_write_captures
    }
}
