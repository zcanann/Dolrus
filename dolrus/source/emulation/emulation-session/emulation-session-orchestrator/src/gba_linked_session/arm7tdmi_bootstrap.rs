use common_errors::DolrusError;

use crate::{GbaLinkedSessionArm7tdmiBootstrapOutcome, GbaLinkedSessionMachineVec};

use super::GbaLinkedSession;

const GBA_ARM7TDMI_BOOTSTRAP_ZERO_PROGRESS_STEP_LIMIT: u32 = 1_000_000;

impl GbaLinkedSession {
    pub fn step_console_until_executed_arm7tdmi_instruction_count(
        &mut self,
        console_index: usize,
        target_instruction_count: u32,
    ) -> Result<(), DolrusError> {
        self.step_console_until_executed_arm7tdmi_instruction_count_with_outcome_and_zero_progress_limit(
            console_index,
            target_instruction_count,
            GBA_ARM7TDMI_BOOTSTRAP_ZERO_PROGRESS_STEP_LIMIT,
        )?;
        Ok(())
    }

    pub fn step_console_until_executed_arm7tdmi_instruction_count_with_outcome(
        &mut self,
        console_index: usize,
        target_instruction_count: u32,
    ) -> Result<GbaLinkedSessionArm7tdmiBootstrapOutcome, DolrusError> {
        self.step_console_until_executed_arm7tdmi_instruction_count_with_outcome_and_zero_progress_limit(
            console_index,
            target_instruction_count,
            GBA_ARM7TDMI_BOOTSTRAP_ZERO_PROGRESS_STEP_LIMIT,
        )
    }

    fn step_console_until_executed_arm7tdmi_instruction_count_with_outcome_and_zero_progress_limit(
        &mut self,
        console_index: usize,
        target_instruction_count: u32,
        zero_progress_step_limit: u32,
    ) -> Result<GbaLinkedSessionArm7tdmiBootstrapOutcome, DolrusError> {
        self.machine(console_index)?;
        let mut executed_instruction_count = 0u32;
        let mut consecutive_zero_progress_step_count = 0u32;
        let mut completed_frame_publications = GbaLinkedSessionMachineVec::new();
        let mut step_outcome = crate::GbaLinkedSessionStepOutcome::default();

        while executed_instruction_count < target_instruction_count {
            self.step_into(1, &mut step_outcome)?;
            if step_outcome.blocked_on_joybus_host_work() {
                return Err(DolrusError::new(format!(
                    "gba linked session could not bootstrap GBA console {console_index} because session stepping became blocked on {} pending JoyBus host command request(s)",
                    step_outcome.pending_joybus_host_command_requests().len()
                )));
            }

            completed_frame_publications.extend(step_outcome.completed_frame_publications().iter().cloned());
            let executed_instruction_count_this_step = step_outcome
                .machine_step_outcome(console_index)
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba linked session could not read the ARM7TDMI bootstrap step outcome for GBA console {console_index}"
                    ))
                })?
                .executed_arm7tdmi_instruction_count();
            if executed_instruction_count_this_step == 0 {
                consecutive_zero_progress_step_count = consecutive_zero_progress_step_count
                    .checked_add(1)
                    .ok_or_else(|| DolrusError::new("gba linked session ARM7TDMI bootstrap zero-progress step count overflowed"))?;
                if consecutive_zero_progress_step_count > zero_progress_step_limit {
                    return Err(DolrusError::new(format!(
                        "gba linked session could not bootstrap GBA console {console_index} because machine stepping made no ARM7TDMI progress for {zero_progress_step_limit} one-cycle steps"
                    )));
                }
                continue;
            }
            consecutive_zero_progress_step_count = 0;
            executed_instruction_count = executed_instruction_count
                .checked_add(executed_instruction_count_this_step)
                .ok_or_else(|| DolrusError::new("gba linked session ARM7TDMI bootstrap instruction count overflowed"))?;
            if executed_instruction_count > target_instruction_count {
                return Err(DolrusError::new(format!(
                    "gba linked session expected exactly {target_instruction_count} ARM7TDMI bootstrap instructions for GBA console {console_index}, but machine stepping executed {executed_instruction_count}"
                )));
            }
        }

        Ok(GbaLinkedSessionArm7tdmiBootstrapOutcome::new(completed_frame_publications))
    }
}

#[cfg(test)]
mod tests {
    use emulation_gba_loader::GbaProgramLoadRequest;
    use emulation_session_types::SessionId;

    use crate::GbaLinkedSessionStepOutcome;

    use super::GbaLinkedSession;

    const GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT: u32 = 1232 * 160;

    #[test]
    fn bootstrap_stepping_executes_the_requested_instruction_count_for_a_loaded_console() {
        std::thread::Builder::new()
            .name("emulation-session-bootstrap-step-success-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(115);
                let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
                let mut session = GbaLinkedSession::from_program_load_requests(
                    session_id,
                    &[GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)],
                )
                .unwrap();

                session
                    .step_console_until_executed_arm7tdmi_instruction_count(0, 1)
                    .unwrap();

                assert_eq!(
                    session
                        .machine(0)
                        .unwrap()
                        .arm7tdmi_register_file()
                        .read_register(0)
                        .unwrap(),
                    1
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn bootstrap_stepping_rejects_consoles_that_never_make_arm7tdmi_progress() {
        std::thread::Builder::new()
            .name("emulation-session-bootstrap-step-zero-progress-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let mut session = GbaLinkedSession::new(SessionId(116), 1).unwrap();

                let bootstrap_error = session
                    .step_console_until_executed_arm7tdmi_instruction_count_with_outcome_and_zero_progress_limit(0, 1, 3)
                    .unwrap_err();

                assert_eq!(
                    bootstrap_error.message(),
                    "gba linked session could not bootstrap GBA console 0 because machine stepping made no ARM7TDMI progress for 3 one-cycle steps"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn bootstrap_stepping_preserves_completed_frame_publications_seen_while_the_target_console_executes() {
        std::thread::Builder::new()
            .name("emulation-session-bootstrap-step-frame-publication-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(117);
                let mut session = GbaLinkedSession::from_optional_program_load_requests(
                    session_id,
                    &[
                        None,
                        Some(GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&0xE3A0_0001u32.to_le_bytes())),
                    ],
                )
                .unwrap();

                let mut step_outcome = GbaLinkedSessionStepOutcome::default();
                session
                    .step_into(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT - 1, &mut step_outcome)
                    .unwrap();

                let bootstrap_outcome = session
                    .step_console_until_executed_arm7tdmi_instruction_count_with_outcome(1, 1)
                    .unwrap();

                assert_eq!(bootstrap_outcome.completed_frame_publications().len(), 1);
                assert_eq!(
                    bootstrap_outcome.completed_frame_publications()[0]
                        .console_handle()
                        .console_index,
                    0
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn bootstrap_stepping_rejects_sessions_that_are_already_blocked_on_pending_joybus_host_work() {
        std::thread::Builder::new()
            .name("emulation-session-bootstrap-step-joybus-blocked-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let mut session = GbaLinkedSession::new(SessionId(118), 1).unwrap();

                session
                    .set_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
                    .unwrap();

                let bootstrap_error = session
                    .step_console_until_executed_arm7tdmi_instruction_count_with_outcome(0, 1)
                    .unwrap_err();

                assert_eq!(
                    bootstrap_error.message(),
                    "gba linked session could not bootstrap GBA console 0 because session stepping became blocked on 1 pending JoyBus host command request(s)"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
