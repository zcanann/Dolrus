use emulation_gba_machine::GbaMachine;

use crate::GbaProgramLoadReport;

#[derive(Debug)]
pub struct GbaLoadedMachine {
    machine: GbaMachine,
    load_report: GbaProgramLoadReport,
}

impl GbaLoadedMachine {
    pub fn new(
        machine: GbaMachine,
        load_report: GbaProgramLoadReport,
    ) -> Self {
        Self { machine, load_report }
    }

    pub const fn machine(&self) -> &GbaMachine {
        &self.machine
    }

    pub fn machine_mut(&mut self) -> &mut GbaMachine {
        &mut self.machine
    }

    pub const fn load_report(&self) -> &GbaProgramLoadReport {
        &self.load_report
    }

    pub fn into_parts(self) -> (GbaMachine, GbaProgramLoadReport) {
        (self.machine, self.load_report)
    }
}
