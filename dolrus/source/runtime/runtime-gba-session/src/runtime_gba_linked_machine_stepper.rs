use common_errors::DolrusError;
use emulation_gba_machine::{GbaMachine, GbaMachineStepCollection, GbaMachineStepOutcome};
use emulation_session_orchestrator::GbaLinkedSessionMachineStepper;
use std::{
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const SERIAL_STEP_MAX_CYCLE_COUNT: u32 = 256;
const LINKED_GBA_MACHINE_STEPPER_THREAD_STACK_SIZE: usize = 16 * 1024 * 1024;

enum MachineStepCommand {
    Step {
        machine_index: usize,
        machine_pointer: usize,
        machine_step_outcome_pointer: usize,
        elapsed_cycles: u32,
        step_collection: GbaMachineStepCollection,
        collect_timing_diagnostics: bool,
    },
    Stop,
}

struct RuntimeGbaLinkedMachineStepWorkerResult {
    step_result: Result<(), DolrusError>,
    machine_step_elapsed_nanoseconds: u64,
}

struct RuntimeGbaLinkedMachineStepWorker {
    command_sender: Sender<MachineStepCommand>,
    result_receiver: Receiver<RuntimeGbaLinkedMachineStepWorkerResult>,
    join_handle: Option<JoinHandle<()>>,
}

pub struct RuntimeGbaLinkedMachineStepper {
    worker_threads: Vec<RuntimeGbaLinkedMachineStepWorker>,
    diagnostics: RuntimeGbaLinkedMachineStepperDiagnostics,
}

impl RuntimeGbaLinkedMachineStepper {
    pub fn new(machine_count: usize) -> Result<Self, DolrusError> {
        let mut worker_threads = Vec::with_capacity(machine_count.saturating_sub(1));
        for machine_index in 1..machine_count {
            let (command_sender, command_receiver) = mpsc::channel();
            let (result_sender, result_receiver) = mpsc::channel();
            let join_handle = thread::Builder::new()
                .name(format!("gba-linked-step-{machine_index}"))
                .stack_size(LINKED_GBA_MACHINE_STEPPER_THREAD_STACK_SIZE)
                .spawn(move || run_machine_step_worker(command_receiver, result_sender))
                .map_err(|error| DolrusError::new(format!("Failed to spawn linked GBA machine worker {machine_index}: {error}")))?;
            worker_threads.push(RuntimeGbaLinkedMachineStepWorker {
                command_sender,
                result_receiver,
                join_handle: Some(join_handle),
            });
        }

        Ok(Self {
            worker_threads,
            diagnostics: RuntimeGbaLinkedMachineStepperDiagnostics::default(),
        })
    }

    pub(crate) fn drain_diagnostics(&mut self) -> RuntimeGbaLinkedMachineStepperDiagnostics {
        std::mem::take(&mut self.diagnostics)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct RuntimeGbaLinkedMachineStepperDiagnostics {
    serial_step_batch_count: u64,
    serial_single_machine_step_batch_count: u64,
    serial_tiny_window_step_batch_count: u64,
    parallel_step_batch_count: u64,
    serial_machine_step_count: u64,
    parallel_machine_step_count: u64,
    parallel_worker_dispatch_count: u64,
    serial_step_elapsed_nanoseconds: u64,
    parallel_batch_elapsed_nanoseconds: u64,
    parallel_command_dispatch_elapsed_nanoseconds: u64,
    parallel_coordinator_step_elapsed_nanoseconds: u64,
    parallel_result_wait_elapsed_nanoseconds: u64,
    parallel_worker_step_elapsed_nanoseconds: u64,
    parallel_fastest_machine_step_elapsed_nanoseconds: u64,
    parallel_slowest_machine_step_elapsed_nanoseconds: u64,
    parallel_machine_step_imbalance_elapsed_nanoseconds: u64,
}

impl RuntimeGbaLinkedMachineStepperDiagnostics {
    pub(crate) const fn serial_step_batch_count(self) -> u64 {
        self.serial_step_batch_count
    }

    pub(crate) const fn serial_single_machine_step_batch_count(self) -> u64 {
        self.serial_single_machine_step_batch_count
    }

    pub(crate) const fn serial_tiny_window_step_batch_count(self) -> u64 {
        self.serial_tiny_window_step_batch_count
    }

    pub(crate) const fn parallel_step_batch_count(self) -> u64 {
        self.parallel_step_batch_count
    }

    pub(crate) const fn serial_machine_step_count(self) -> u64 {
        self.serial_machine_step_count
    }

    pub(crate) const fn parallel_machine_step_count(self) -> u64 {
        self.parallel_machine_step_count
    }

    pub(crate) const fn parallel_worker_dispatch_count(self) -> u64 {
        self.parallel_worker_dispatch_count
    }

    pub(crate) const fn serial_step_elapsed_nanoseconds(self) -> u64 {
        self.serial_step_elapsed_nanoseconds
    }

    pub(crate) const fn parallel_batch_elapsed_nanoseconds(self) -> u64 {
        self.parallel_batch_elapsed_nanoseconds
    }

    pub(crate) const fn parallel_command_dispatch_elapsed_nanoseconds(self) -> u64 {
        self.parallel_command_dispatch_elapsed_nanoseconds
    }

    pub(crate) const fn parallel_coordinator_step_elapsed_nanoseconds(self) -> u64 {
        self.parallel_coordinator_step_elapsed_nanoseconds
    }

    pub(crate) const fn parallel_result_wait_elapsed_nanoseconds(self) -> u64 {
        self.parallel_result_wait_elapsed_nanoseconds
    }

    pub(crate) const fn parallel_worker_step_elapsed_nanoseconds(self) -> u64 {
        self.parallel_worker_step_elapsed_nanoseconds
    }

    pub(crate) const fn parallel_fastest_machine_step_elapsed_nanoseconds(self) -> u64 {
        self.parallel_fastest_machine_step_elapsed_nanoseconds
    }

    pub(crate) const fn parallel_slowest_machine_step_elapsed_nanoseconds(self) -> u64 {
        self.parallel_slowest_machine_step_elapsed_nanoseconds
    }

    pub(crate) const fn parallel_machine_step_imbalance_elapsed_nanoseconds(self) -> u64 {
        self.parallel_machine_step_imbalance_elapsed_nanoseconds
    }
}

impl Drop for RuntimeGbaLinkedMachineStepper {
    fn drop(&mut self) {
        for worker_thread in &self.worker_threads {
            let _ = worker_thread.command_sender.send(MachineStepCommand::Stop);
        }

        for worker_thread in &mut self.worker_threads {
            if let Some(join_handle) = worker_thread.join_handle.take() {
                let _ = join_handle.join();
            }
        }
    }
}

impl GbaLinkedSessionMachineStepper for RuntimeGbaLinkedMachineStepper {
    fn step_machines_into_outcomes(
        &mut self,
        machines: &mut [GbaMachine],
        elapsed_cycles: u32,
        machine_step_outcomes: &mut [GbaMachineStepOutcome],
        step_collection: GbaMachineStepCollection,
    ) -> Result<(), DolrusError> {
        debug_assert_eq!(machines.len(), machine_step_outcomes.len());
        debug_assert_eq!(self.worker_threads.len(), machines.len().saturating_sub(1));

        if machines.is_empty() {
            return Ok(());
        }

        let collect_timing_diagnostics = step_collection.collect_stepper_timing_diagnostics();

        if should_step_machines_serially(machines.len(), elapsed_cycles) {
            let serial_step_start = collect_timing_diagnostics.then(Instant::now);
            self.diagnostics.serial_step_batch_count = self.diagnostics.serial_step_batch_count.saturating_add(1);
            if machines.len() <= 1 {
                self.diagnostics.serial_single_machine_step_batch_count = self
                    .diagnostics
                    .serial_single_machine_step_batch_count
                    .saturating_add(1);
            } else {
                self.diagnostics.serial_tiny_window_step_batch_count = self
                    .diagnostics
                    .serial_tiny_window_step_batch_count
                    .saturating_add(1);
            }
            self.diagnostics.serial_machine_step_count = self
                .diagnostics
                .serial_machine_step_count
                .saturating_add(machines.len() as u64);
            for (machine_index, (machine, machine_step_outcome)) in machines
                .iter_mut()
                .zip(machine_step_outcomes.iter_mut())
                .enumerate()
            {
                step_machine_with_error_context(machine, machine_step_outcome, elapsed_cycles, step_collection, Some(machine_index))?;
            }
            if let Some(serial_step_start) = serial_step_start {
                self.diagnostics.serial_step_elapsed_nanoseconds = self
                    .diagnostics
                    .serial_step_elapsed_nanoseconds
                    .saturating_add(duration_nanoseconds(serial_step_start.elapsed()));
            }

            return Ok(());
        }

        let parallel_batch_start = collect_timing_diagnostics.then(Instant::now);
        self.diagnostics.parallel_step_batch_count = self.diagnostics.parallel_step_batch_count.saturating_add(1);
        self.diagnostics.parallel_machine_step_count = self
            .diagnostics
            .parallel_machine_step_count
            .saturating_add(machines.len() as u64);
        self.diagnostics.parallel_worker_dispatch_count = self
            .diagnostics
            .parallel_worker_dispatch_count
            .saturating_add(self.worker_threads.len() as u64);

        // SAFETY:
        // Each helper thread receives raw pointers to a distinct machine/outcome slot pair in
        // `machines[1..]` / `machine_step_outcomes[1..]`. The coordinator thread only touches slot
        // zero while helpers are running, and waits for every helper result before accessing the
        // remaining slots again.
        let command_dispatch_start = collect_timing_diagnostics.then(Instant::now);
        for (worker_index, (worker_thread, (machine, machine_step_outcome))) in self
            .worker_threads
            .iter()
            .zip(
                machines[1..]
                    .iter_mut()
                    .zip(machine_step_outcomes[1..].iter_mut()),
            )
            .enumerate()
        {
            worker_thread
                .command_sender
                .send(MachineStepCommand::Step {
                    machine_index: worker_index.saturating_add(1),
                    machine_pointer: machine as *mut GbaMachine as usize,
                    machine_step_outcome_pointer: machine_step_outcome as *mut GbaMachineStepOutcome as usize,
                    elapsed_cycles,
                    step_collection,
                    collect_timing_diagnostics,
                })
                .map_err(|error| DolrusError::new(format!("Failed to dispatch linked GBA machine step job: {error}")))?;
        }
        if let Some(command_dispatch_start) = command_dispatch_start {
            self.diagnostics.parallel_command_dispatch_elapsed_nanoseconds = self
                .diagnostics
                .parallel_command_dispatch_elapsed_nanoseconds
                .saturating_add(duration_nanoseconds(command_dispatch_start.elapsed()));
        }

        let coordinator_step_start = collect_timing_diagnostics.then(Instant::now);
        let main_thread_step_result =
            step_machine_with_error_context(&mut machines[0], &mut machine_step_outcomes[0], elapsed_cycles, step_collection, Some(0));
        let coordinator_step_elapsed_nanoseconds = coordinator_step_start
            .map(|coordinator_step_start| duration_nanoseconds(coordinator_step_start.elapsed()))
            .unwrap_or(0);
        if collect_timing_diagnostics {
            self.diagnostics.parallel_coordinator_step_elapsed_nanoseconds = self
                .diagnostics
                .parallel_coordinator_step_elapsed_nanoseconds
                .saturating_add(coordinator_step_elapsed_nanoseconds);
        }
        let mut step_error = main_thread_step_result.err();
        let mut fastest_machine_step_elapsed_nanoseconds = coordinator_step_elapsed_nanoseconds;
        let mut slowest_machine_step_elapsed_nanoseconds = coordinator_step_elapsed_nanoseconds;

        let result_wait_start = collect_timing_diagnostics.then(Instant::now);
        for worker_thread in &self.worker_threads {
            match worker_thread.result_receiver.recv() {
                Ok(worker_result) => {
                    if collect_timing_diagnostics {
                        fastest_machine_step_elapsed_nanoseconds = fastest_machine_step_elapsed_nanoseconds.min(worker_result.machine_step_elapsed_nanoseconds);
                        slowest_machine_step_elapsed_nanoseconds = slowest_machine_step_elapsed_nanoseconds.max(worker_result.machine_step_elapsed_nanoseconds);
                    }
                    self.diagnostics.parallel_worker_step_elapsed_nanoseconds = self
                        .diagnostics
                        .parallel_worker_step_elapsed_nanoseconds
                        .saturating_add(worker_result.machine_step_elapsed_nanoseconds);
                    match worker_result.step_result {
                        Ok(()) => {}
                        Err(error) if step_error.is_none() => step_error = Some(error),
                        Err(_) => {}
                    }
                }
                Err(error) if step_error.is_none() => {
                    step_error = Some(DolrusError::new(format!(
                        "Linked GBA machine worker stopped before reporting a step result: {error}"
                    )));
                }
                Err(_) => {}
            }
        }
        if collect_timing_diagnostics {
            self.diagnostics
                .parallel_fastest_machine_step_elapsed_nanoseconds = self
                .diagnostics
                .parallel_fastest_machine_step_elapsed_nanoseconds
                .saturating_add(fastest_machine_step_elapsed_nanoseconds);
            self.diagnostics
                .parallel_slowest_machine_step_elapsed_nanoseconds = self
                .diagnostics
                .parallel_slowest_machine_step_elapsed_nanoseconds
                .saturating_add(slowest_machine_step_elapsed_nanoseconds);
            self.diagnostics
                .parallel_machine_step_imbalance_elapsed_nanoseconds = self
                .diagnostics
                .parallel_machine_step_imbalance_elapsed_nanoseconds
                .saturating_add(slowest_machine_step_elapsed_nanoseconds.saturating_sub(fastest_machine_step_elapsed_nanoseconds));
        }
        if let Some(result_wait_start) = result_wait_start {
            self.diagnostics.parallel_result_wait_elapsed_nanoseconds = self
                .diagnostics
                .parallel_result_wait_elapsed_nanoseconds
                .saturating_add(duration_nanoseconds(result_wait_start.elapsed()));
        }
        if let Some(parallel_batch_start) = parallel_batch_start {
            self.diagnostics.parallel_batch_elapsed_nanoseconds = self
                .diagnostics
                .parallel_batch_elapsed_nanoseconds
                .saturating_add(duration_nanoseconds(parallel_batch_start.elapsed()));
        }

        if let Some(step_error) = step_error {
            return Err(step_error);
        }

        Ok(())
    }
}

const fn should_step_machines_serially(
    machine_count: usize,
    elapsed_cycles: u32,
) -> bool {
    machine_count <= 1 || elapsed_cycles <= SERIAL_STEP_MAX_CYCLE_COUNT
}

fn run_machine_step_worker(
    command_receiver: Receiver<MachineStepCommand>,
    result_sender: Sender<RuntimeGbaLinkedMachineStepWorkerResult>,
) {
    while let Ok(command) = command_receiver.recv() {
        match command {
            MachineStepCommand::Step {
                machine_index,
                machine_pointer,
                machine_step_outcome_pointer,
                elapsed_cycles,
                step_collection,
                collect_timing_diagnostics,
            } => {
                let machine_step_start = collect_timing_diagnostics.then(Instant::now);
                let step_result = unsafe {
                    let machine = &mut *(machine_pointer as *mut GbaMachine);
                    let machine_step_outcome = &mut *(machine_step_outcome_pointer as *mut GbaMachineStepOutcome);
                    step_machine_with_error_context(machine, machine_step_outcome, elapsed_cycles, step_collection, Some(machine_index))
                };
                let machine_step_elapsed_nanoseconds = machine_step_start
                    .map(|machine_step_start| duration_nanoseconds(machine_step_start.elapsed()))
                    .unwrap_or(0);

                if result_sender
                    .send(RuntimeGbaLinkedMachineStepWorkerResult {
                        step_result,
                        machine_step_elapsed_nanoseconds,
                    })
                    .is_err()
                {
                    return;
                }
            }
            MachineStepCommand::Stop => return,
        }
    }
}

fn duration_nanoseconds(duration: Duration) -> u64 {
    duration.as_nanos().min(u128::from(u64::MAX)) as u64
}

fn step_machine_with_error_context(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    elapsed_cycles: u32,
    step_collection: GbaMachineStepCollection,
    machine_index: Option<usize>,
) -> Result<(), DolrusError> {
    let before_state = machine.runtime_state().ok();
    match machine.step_into_with_collection(elapsed_cycles, machine_step_outcome, step_collection) {
        Ok(()) => Ok(()),
        Err(error) => {
            let after_state = machine.runtime_state().ok();
            let machine_label = machine_index
                .map(|machine_index| machine_index.to_string())
                .unwrap_or_else(|| "worker".to_string());
            Err(DolrusError::new(format!(
                "{} [machine={} elapsed_cycles={} before={} after={}]",
                error.message(),
                machine_label,
                elapsed_cycles,
                format_runtime_state(before_state),
                format_runtime_state(after_state),
            )))
        }
    }
}

fn format_runtime_state(runtime_state: Option<emulation_gba_machine::GbaMachineRuntimeState>) -> String {
    let Some(runtime_state) = runtime_state else {
        return "unavailable".to_string();
    };
    let instruction_address = runtime_state
        .current_instruction_address()
        .map(|address| format!("0x{address:08X}"))
        .unwrap_or_else(|| "none".to_string());
    format!(
        "pc={} mode={:?} irq_disabled={} low_power={:?} ime=0x{:04X} ie=0x{:04X} if=0x{:04X}",
        instruction_address,
        runtime_state.execution_mode(),
        runtime_state.irq_disabled(),
        runtime_state.low_power_state(),
        runtime_state.master_interrupt_enable_raw_value(),
        runtime_state.interrupt_enable_raw_value(),
        runtime_state.interrupt_request_raw_value(),
    )
}

#[cfg(test)]
mod tests {
    use super::{RuntimeGbaLinkedMachineStepperDiagnostics, should_step_machines_serially};

    #[test]
    fn small_linked_session_steps_use_serial_fallback() {
        assert!(should_step_machines_serially(4, 63));
        assert!(should_step_machines_serially(4, 255));
        assert!(should_step_machines_serially(4, 256));
    }

    #[test]
    fn larger_linked_session_steps_use_worker_threads() {
        assert!(!should_step_machines_serially(2, 257));
        assert!(!should_step_machines_serially(4, 4096));
    }

    #[test]
    fn single_machine_steps_do_not_use_worker_threads() {
        assert!(should_step_machines_serially(1, 4096));
    }

    #[test]
    fn stepper_diagnostics_expose_serial_and_parallel_counts() {
        let diagnostics = RuntimeGbaLinkedMachineStepperDiagnostics {
            serial_step_batch_count: 2,
            serial_single_machine_step_batch_count: 3,
            serial_tiny_window_step_batch_count: 4,
            parallel_step_batch_count: 5,
            serial_machine_step_count: 6,
            parallel_machine_step_count: 7,
            parallel_worker_dispatch_count: 8,
            serial_step_elapsed_nanoseconds: 9,
            parallel_batch_elapsed_nanoseconds: 10,
            parallel_command_dispatch_elapsed_nanoseconds: 11,
            parallel_coordinator_step_elapsed_nanoseconds: 12,
            parallel_result_wait_elapsed_nanoseconds: 13,
            parallel_worker_step_elapsed_nanoseconds: 14,
            parallel_fastest_machine_step_elapsed_nanoseconds: 15,
            parallel_slowest_machine_step_elapsed_nanoseconds: 16,
            parallel_machine_step_imbalance_elapsed_nanoseconds: 17,
        };

        assert_eq!(diagnostics.serial_step_batch_count(), 2);
        assert_eq!(diagnostics.serial_single_machine_step_batch_count(), 3);
        assert_eq!(diagnostics.serial_tiny_window_step_batch_count(), 4);
        assert_eq!(diagnostics.parallel_step_batch_count(), 5);
        assert_eq!(diagnostics.serial_machine_step_count(), 6);
        assert_eq!(diagnostics.parallel_machine_step_count(), 7);
        assert_eq!(diagnostics.parallel_worker_dispatch_count(), 8);
        assert_eq!(diagnostics.serial_step_elapsed_nanoseconds(), 9);
        assert_eq!(diagnostics.parallel_batch_elapsed_nanoseconds(), 10);
        assert_eq!(diagnostics.parallel_command_dispatch_elapsed_nanoseconds(), 11);
        assert_eq!(diagnostics.parallel_coordinator_step_elapsed_nanoseconds(), 12);
        assert_eq!(diagnostics.parallel_result_wait_elapsed_nanoseconds(), 13);
        assert_eq!(diagnostics.parallel_worker_step_elapsed_nanoseconds(), 14);
        assert_eq!(diagnostics.parallel_fastest_machine_step_elapsed_nanoseconds(), 15);
        assert_eq!(diagnostics.parallel_slowest_machine_step_elapsed_nanoseconds(), 16);
        assert_eq!(diagnostics.parallel_machine_step_imbalance_elapsed_nanoseconds(), 17);
    }
}
