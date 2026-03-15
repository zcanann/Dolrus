use std::thread;

use common_errors::DolrusError;
use emulation_gba_loader::GbaProgramLoadReport;
use emulation_session_orchestrator::GbaLinkedSessionCompletedFramePublication;
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_driver::{
    HeadlessGbaLinkedSessionDriver, HeadlessGbaLinkedSessionRunReport, HeadlessGbaLinkedSessionServicedJoybusCommand,
};

const DEFAULT_GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT: u32 = 1232 * 160;
const HEADLESS_EMULATION_THREAD_STACK_SIZE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionRunMode {
    UntilCompletedFramePublicationCount { target_completed_frame_publication_count: usize },
    ForSessionStepCount { target_session_step_count: usize },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionRunConfiguration {
    session_id: SessionId,
    machine_count: usize,
    elapsed_cycles_per_step: u32,
    run_mode: HeadlessGbaLinkedSessionRunMode,
}

impl Default for HeadlessGbaLinkedSessionRunConfiguration {
    fn default() -> Self {
        Self {
            session_id: SessionId(0),
            machine_count: 1,
            elapsed_cycles_per_step: DEFAULT_GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT,
            run_mode: HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
                target_completed_frame_publication_count: 1,
            },
        }
    }
}

impl HeadlessGbaLinkedSessionRunConfiguration {
    pub const fn session_id(&self) -> SessionId {
        self.session_id
    }

    pub const fn machine_count(&self) -> usize {
        self.machine_count
    }

    pub const fn elapsed_cycles_per_step(&self) -> u32 {
        self.elapsed_cycles_per_step
    }

    pub const fn run_mode(&self) -> HeadlessGbaLinkedSessionRunMode {
        self.run_mode
    }

    pub const fn with_session_id(
        self,
        session_id: SessionId,
    ) -> Self {
        Self { session_id, ..self }
    }

    pub const fn with_machine_count(
        self,
        machine_count: usize,
    ) -> Self {
        Self { machine_count, ..self }
    }

    pub const fn with_elapsed_cycles_per_step(
        self,
        elapsed_cycles_per_step: u32,
    ) -> Self {
        Self {
            elapsed_cycles_per_step,
            ..self
        }
    }

    pub const fn with_target_completed_frame_publication_count(
        self,
        target_completed_frame_publication_count: usize,
    ) -> Self {
        Self {
            run_mode: HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
                target_completed_frame_publication_count,
            },
            ..self
        }
    }

    pub const fn with_target_session_step_count(
        self,
        target_session_step_count: usize,
    ) -> Self {
        Self {
            run_mode: HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count },
            ..self
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionRunOutcome {
    session_id: SessionId,
    attached_console_count: usize,
    machine_load_reports: Vec<Option<GbaProgramLoadReport>>,
    run_report: HeadlessGbaLinkedSessionRunReport,
}

impl HeadlessGbaLinkedSessionRunOutcome {
    pub const fn session_id(&self) -> SessionId {
        self.session_id
    }

    pub const fn attached_console_count(&self) -> usize {
        self.attached_console_count
    }

    pub fn machine_load_report_count(&self) -> usize {
        self.machine_load_reports.iter().flatten().count()
    }

    pub fn machine_load_report(
        &self,
        console_index: usize,
    ) -> Option<&GbaProgramLoadReport> {
        self.machine_load_reports
            .get(console_index)
            .and_then(Option::as_ref)
    }

    pub fn machine_load_reports(&self) -> impl Iterator<Item = (usize, &GbaProgramLoadReport)> + '_ {
        self.machine_load_reports
            .iter()
            .enumerate()
            .filter_map(|(console_index, machine_load_report)| {
                machine_load_report
                    .as_ref()
                    .map(|machine_load_report| (console_index, machine_load_report))
            })
    }

    pub fn blocked_on_joybus_host_work_count(&self) -> usize {
        self.run_report.blocked_on_joybus_host_work_count()
    }

    pub fn completed_frame_publication_count(&self) -> usize {
        self.run_report.completed_frame_publication_count()
    }

    pub fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        self.run_report.completed_frame_publications()
    }

    pub fn first_frame_captured_scanline_count(&self) -> Option<u16> {
        self.run_report
            .completed_frame_publications()
            .first()
            .map(|completed_frame_publication| {
                completed_frame_publication
                    .completed_frame()
                    .visible_frame()
                    .captured_scanline_count()
            })
    }

    pub fn first_frame_index(&self) -> Option<u64> {
        self.run_report
            .completed_frame_publications()
            .first()
            .map(|completed_frame_publication| completed_frame_publication.completed_frame().frame_index().0)
    }

    pub fn last_frame_index(&self) -> Option<u64> {
        self.run_report
            .completed_frame_publications()
            .last()
            .map(|completed_frame_publication| completed_frame_publication.completed_frame().frame_index().0)
    }

    pub fn serviced_joybus_command_count(&self) -> usize {
        self.run_report.serviced_joybus_command_count()
    }

    pub fn serviced_joybus_commands(&self) -> &[HeadlessGbaLinkedSessionServicedJoybusCommand] {
        self.run_report.serviced_joybus_commands()
    }

    pub const fn session_step_count(&self) -> usize {
        self.run_report.session_step_count()
    }
}

pub fn run_gba_linked_session_on_emulation_thread(
    configuration: HeadlessGbaLinkedSessionRunConfiguration
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    let runner_thread = thread::Builder::new()
        .name("app-headless-gba-runner".to_owned())
        .stack_size(HEADLESS_EMULATION_THREAD_STACK_SIZE_BYTES)
        .spawn(move || run_gba_linked_session(configuration))
        .map_err(|error| DolrusError::new(format!("app-headless could not start the GBA runner thread: {error}")))?;

    runner_thread.join().map_err(join_panic_to_dolrus_error)?
}

pub fn run_gba_linked_session_driver_on_emulation_thread(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: HeadlessGbaLinkedSessionDriver,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    let runner_thread = thread::Builder::new()
        .name("app-headless-gba-runner".to_owned())
        .stack_size(HEADLESS_EMULATION_THREAD_STACK_SIZE_BYTES)
        .spawn(move || run_gba_linked_session_with_driver(configuration, linked_session_driver))
        .map_err(|error| DolrusError::new(format!("app-headless could not start the GBA runner thread: {error}")))?;

    runner_thread.join().map_err(join_panic_to_dolrus_error)?
}

fn run_gba_linked_session(configuration: HeadlessGbaLinkedSessionRunConfiguration) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    let linked_session_driver = HeadlessGbaLinkedSessionDriver::new(configuration.session_id(), configuration.machine_count())?;
    run_gba_linked_session_with_driver(configuration, linked_session_driver)
}

fn run_gba_linked_session_with_driver(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    mut linked_session_driver: HeadlessGbaLinkedSessionDriver,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    validate_driver_matches_run_configuration(configuration, &linked_session_driver)?;

    let run_report = match configuration.run_mode() {
        HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
            target_completed_frame_publication_count,
        } => linked_session_driver
            .run_until_completed_frame_publication_count(configuration.elapsed_cycles_per_step(), target_completed_frame_publication_count)?,
        HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count } => {
            linked_session_driver.run_for_session_step_count(configuration.elapsed_cycles_per_step(), target_session_step_count)?
        }
    };

    let topology_summary = linked_session_driver.linked_session().topology_summary();
    let machine_load_reports = collect_machine_load_reports(&linked_session_driver)?;

    Ok(HeadlessGbaLinkedSessionRunOutcome {
        session_id: topology_summary.session_id(),
        attached_console_count: linked_session_driver
            .linked_session()
            .topology_summary()
            .console_handles()
            .len(),
        machine_load_reports,
        run_report,
    })
}

fn validate_driver_matches_run_configuration(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
) -> Result<(), DolrusError> {
    let topology_summary = linked_session_driver.linked_session().topology_summary();
    let attached_console_count = topology_summary.console_handles().len();

    if topology_summary.session_id() != configuration.session_id() {
        return Err(DolrusError::new(format!(
            "app-headless expected linked-session driver session id {} from the run configuration, but the provided driver uses session id {}",
            configuration.session_id().0,
            topology_summary.session_id().0
        )));
    }

    if attached_console_count != configuration.machine_count() {
        return Err(DolrusError::new(format!(
            "app-headless expected {} attached GBA consoles from the run configuration, but the provided driver contains {attached_console_count}",
            configuration.machine_count()
        )));
    }

    Ok(())
}

fn collect_machine_load_reports(linked_session_driver: &HeadlessGbaLinkedSessionDriver) -> Result<Vec<Option<GbaProgramLoadReport>>, DolrusError> {
    (0..linked_session_driver
        .linked_session()
        .topology_summary()
        .console_handles()
        .len())
        .map(|console_index| {
            linked_session_driver
                .machine_load_report(console_index)
                .map(|machine_load_report| machine_load_report.cloned())
        })
        .collect()
}

fn join_panic_to_dolrus_error(panic_payload: Box<dyn std::any::Any + Send>) -> DolrusError {
    if let Some(panic_message) = panic_payload.downcast_ref::<String>() {
        return DolrusError::new(format!("app-headless GBA runner thread panicked: {panic_message}"));
    }
    if let Some(panic_message) = panic_payload.downcast_ref::<&str>() {
        return DolrusError::new(format!("app-headless GBA runner thread panicked: {panic_message}"));
    }

    DolrusError::new("app-headless GBA runner thread panicked with a non-string payload")
}

#[cfg(test)]
mod tests {
    use emulation_gba_loader::GbaProgramLoadRequest;
    use emulation_session_types::SessionId;

    use super::{HeadlessGbaLinkedSessionRunConfiguration, HeadlessGbaLinkedSessionRunMode, run_gba_linked_session, run_gba_linked_session_with_driver};
    use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;

    #[test]
    fn run_gba_linked_session_returns_frame_details_when_publications_are_requested() {
        let run_outcome = run_gba_linked_session(HeadlessGbaLinkedSessionRunConfiguration::default()).unwrap();

        assert_eq!(run_outcome.session_id(), SessionId(0));
        assert_eq!(run_outcome.attached_console_count(), 1);
        assert_eq!(run_outcome.machine_load_report_count(), 0);
        assert_eq!(run_outcome.completed_frame_publication_count(), 1);
        assert_eq!(run_outcome.serviced_joybus_command_count(), 0);
        assert_eq!(run_outcome.blocked_on_joybus_host_work_count(), 0);
        assert_eq!(run_outcome.session_step_count(), 1);
        assert_eq!(run_outcome.first_frame_index(), Some(0));
        assert_eq!(run_outcome.last_frame_index(), Some(0));
        assert_eq!(run_outcome.first_frame_captured_scanline_count(), Some(160));
    }

    #[test]
    fn run_gba_linked_session_allows_zero_publication_targets_without_frame_details() {
        let run_outcome = run_gba_linked_session(HeadlessGbaLinkedSessionRunConfiguration::default().with_target_completed_frame_publication_count(0)).unwrap();

        assert_eq!(run_outcome.session_id(), SessionId(0));
        assert_eq!(run_outcome.attached_console_count(), 1);
        assert_eq!(run_outcome.machine_load_report_count(), 0);
        assert_eq!(run_outcome.completed_frame_publication_count(), 0);
        assert_eq!(run_outcome.serviced_joybus_command_count(), 0);
        assert_eq!(run_outcome.blocked_on_joybus_host_work_count(), 0);
        assert_eq!(run_outcome.session_step_count(), 0);
        assert_eq!(run_outcome.first_frame_index(), None);
        assert_eq!(run_outcome.last_frame_index(), None);
        assert_eq!(run_outcome.first_frame_captured_scanline_count(), None);
    }

    #[test]
    fn run_gba_linked_session_respects_fixed_step_batch_mode() {
        let run_outcome = run_gba_linked_session(HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(2)).unwrap();

        assert_eq!(run_outcome.session_id(), SessionId(0));
        assert_eq!(run_outcome.attached_console_count(), 1);
        assert_eq!(run_outcome.machine_load_report_count(), 0);
        assert_eq!(run_outcome.completed_frame_publication_count(), 1);
        assert_eq!(run_outcome.serviced_joybus_command_count(), 0);
        assert_eq!(run_outcome.blocked_on_joybus_host_work_count(), 0);
        assert_eq!(run_outcome.session_step_count(), 2);
        assert_eq!(run_outcome.first_frame_index(), Some(0));
        assert_eq!(run_outcome.last_frame_index(), Some(0));
        assert_eq!(run_outcome.first_frame_captured_scanline_count(), Some(160));
    }

    #[test]
    fn default_run_configuration_targets_completed_frame_publications() {
        assert_eq!(
            HeadlessGbaLinkedSessionRunConfiguration::default().run_mode(),
            HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
                target_completed_frame_publication_count: 1,
            }
        );
    }

    #[test]
    fn run_gba_linked_session_with_driver_preserves_per_console_load_reports() {
        std::thread::Builder::new()
            .name("app-headless-gba-runner-load-report-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(91);
                let bios_bytes = vec![0u8; 0x0000_4000];
                let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
                let driver = HeadlessGbaLinkedSessionDriver::from_program_load_requests(
                    session_id,
                    &[
                        GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes),
                        GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes),
                    ],
                )
                .unwrap();
                let run_outcome = run_gba_linked_session_with_driver(
                    HeadlessGbaLinkedSessionRunConfiguration::default()
                        .with_session_id(session_id)
                        .with_machine_count(2)
                        .with_target_completed_frame_publication_count(0),
                    driver,
                )
                .unwrap();

                assert_eq!(run_outcome.session_id(), session_id);
                assert_eq!(run_outcome.attached_console_count(), 2);
                assert_eq!(run_outcome.machine_load_report_count(), 2);
                assert_eq!(format!("{:?}", run_outcome.machine_load_report(0).unwrap().boot_path()), "Bios");
                assert_eq!(format!("{:?}", run_outcome.machine_load_report(1).unwrap().boot_path()), "Multiboot");
                assert!(
                    run_outcome
                        .machine_load_report(0)
                        .unwrap()
                        .firmware_metadata()
                        .is_some()
                );
                assert!(
                    run_outcome
                        .machine_load_report(1)
                        .unwrap()
                        .cartridge_metadata()
                        .is_none()
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_gba_linked_session_with_driver_rejects_configuration_mismatches() {
        let driver = HeadlessGbaLinkedSessionDriver::new(SessionId(92), 1).unwrap();

        let run_error =
            run_gba_linked_session_with_driver(HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(SessionId(93)), driver).unwrap_err();

        assert_eq!(
            run_error.message(),
            "app-headless expected linked-session driver session id 93 from the run configuration, but the provided driver uses session id 92"
        );
    }
}
