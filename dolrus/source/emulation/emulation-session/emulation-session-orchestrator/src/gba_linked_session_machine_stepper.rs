use common_errors::DolrusError;
use emulation_gba_machine::{GbaMachine, GbaMachineStepCollection, GbaMachineStepOutcome};

pub trait GbaLinkedSessionMachineStepper {
    fn step_machines_into_outcomes(
        &mut self,
        machines: &mut [GbaMachine],
        elapsed_cycles: u32,
        machine_step_outcomes: &mut [GbaMachineStepOutcome],
        step_collection: GbaMachineStepCollection,
    ) -> Result<(), DolrusError>;
}

#[derive(Default)]
pub struct SerialGbaLinkedSessionMachineStepper;

impl GbaLinkedSessionMachineStepper for SerialGbaLinkedSessionMachineStepper {
    fn step_machines_into_outcomes(
        &mut self,
        machines: &mut [GbaMachine],
        elapsed_cycles: u32,
        machine_step_outcomes: &mut [GbaMachineStepOutcome],
        step_collection: GbaMachineStepCollection,
    ) -> Result<(), DolrusError> {
        for (machine, machine_step_outcome) in machines.iter_mut().zip(machine_step_outcomes.iter_mut()) {
            machine.step_into_with_collection(elapsed_cycles, machine_step_outcome, step_collection)?;
        }

        Ok(())
    }
}
