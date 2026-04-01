use common_errors::DolrusError;

use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
    HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
};
use crate::headless_gba_linked_session_joybus_host_transfer_script::{
    HeadlessGbaLinkedSessionJoybusHostTransferScript, HeadlessGbaLinkedSessionJoybusHostTransferStep,
};
use crate::headless_gba_linked_session_joybus_mode_script::{HeadlessGbaLinkedSessionJoybusModeScript, HeadlessGbaLinkedSessionJoybusModeStep};
use crate::headless_gba_linked_session_joybus_packet_script::{HeadlessGbaLinkedSessionJoybusPacketScript, HeadlessGbaLinkedSessionJoybusPacketStep};
use crate::headless_gba_linked_session_program_update_script::{HeadlessGbaLinkedSessionProgramUpdateScript, HeadlessGbaLinkedSessionProgramUpdateStep};

pub(crate) struct HeadlessGbaLinkedSessionMediaOwnerStepScripts<'a> {
    cartridge_save_writeback_script: &'a HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    program_update_script: &'a HeadlessGbaLinkedSessionProgramUpdateScript,
    joybus_mode_script: &'a HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: &'a HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: &'a HeadlessGbaLinkedSessionJoybusPacketScript,
}

impl<'a> HeadlessGbaLinkedSessionMediaOwnerStepScripts<'a> {
    pub(crate) fn new(
        cartridge_save_writeback_script: &'a HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
        program_update_script: &'a HeadlessGbaLinkedSessionProgramUpdateScript,
        joybus_mode_script: &'a HeadlessGbaLinkedSessionJoybusModeScript,
        joybus_host_transfer_script: &'a HeadlessGbaLinkedSessionJoybusHostTransferScript,
        joybus_packet_script: &'a HeadlessGbaLinkedSessionJoybusPacketScript,
    ) -> Self {
        Self {
            cartridge_save_writeback_script,
            program_update_script,
            joybus_mode_script,
            joybus_host_transfer_script,
            joybus_packet_script,
        }
    }

    pub(crate) fn highest_session_step_index(&self) -> Option<usize> {
        [
            self.cartridge_save_writeback_script
                .writeback_steps()
                .last()
                .map(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::session_step_index),
            self.program_update_script
                .program_update_steps()
                .last()
                .map(HeadlessGbaLinkedSessionProgramUpdateStep::session_step_index),
            self.joybus_mode_script
                .joybus_mode_steps()
                .last()
                .map(HeadlessGbaLinkedSessionJoybusModeStep::session_step_index),
            self.joybus_host_transfer_script
                .joybus_host_transfer_steps()
                .last()
                .map(HeadlessGbaLinkedSessionJoybusHostTransferStep::session_step_index),
            self.joybus_packet_script
                .joybus_packet_steps()
                .last()
                .map(HeadlessGbaLinkedSessionJoybusPacketStep::session_step_index),
        ]
        .into_iter()
        .flatten()
        .max()
    }
}

#[derive(Default)]
pub(crate) struct HeadlessGbaLinkedSessionMediaOwnerStepCursor {
    next_cartridge_save_writeback_step_index: usize,
    next_program_update_step_index: usize,
    next_joybus_mode_step_index: usize,
    next_joybus_host_transfer_step_index: usize,
    next_joybus_packet_step_index: usize,
}

pub(crate) trait HeadlessGbaLinkedSessionMediaOwnerStepVisitor {
    fn visit_writeback_step(
        &mut self,
        writeback_step: &HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
    ) -> Result<(), DolrusError>;

    fn visit_program_update_step(
        &mut self,
        program_update_step: &HeadlessGbaLinkedSessionProgramUpdateStep,
    ) -> Result<(), DolrusError>;

    fn visit_joybus_mode_step(
        &mut self,
        joybus_mode_step: &HeadlessGbaLinkedSessionJoybusModeStep,
    ) -> Result<(), DolrusError>;

    fn visit_joybus_host_transfer_step(
        &mut self,
        joybus_host_transfer_step: &HeadlessGbaLinkedSessionJoybusHostTransferStep,
    ) -> Result<(), DolrusError>;

    fn visit_joybus_packet_step(
        &mut self,
        joybus_packet_step: &HeadlessGbaLinkedSessionJoybusPacketStep,
    ) -> Result<(), DolrusError>;
}

pub(crate) fn visit_media_owner_steps_for_session_step(
    media_owner_step_scripts: &HeadlessGbaLinkedSessionMediaOwnerStepScripts<'_>,
    media_owner_step_cursor: &mut HeadlessGbaLinkedSessionMediaOwnerStepCursor,
    session_step_index: usize,
    media_owner_step_visitor: &mut impl HeadlessGbaLinkedSessionMediaOwnerStepVisitor,
) -> Result<(), DolrusError> {
    visit_steps_for_session_step(
        media_owner_step_scripts
            .cartridge_save_writeback_script
            .writeback_steps(),
        &mut media_owner_step_cursor.next_cartridge_save_writeback_step_index,
        session_step_index,
        HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::session_step_index,
        &mut |writeback_step| media_owner_step_visitor.visit_writeback_step(writeback_step),
        "cartridge save writeback",
    )?;
    visit_steps_for_session_step(
        media_owner_step_scripts
            .program_update_script
            .program_update_steps(),
        &mut media_owner_step_cursor.next_program_update_step_index,
        session_step_index,
        HeadlessGbaLinkedSessionProgramUpdateStep::session_step_index,
        &mut |program_update_step| media_owner_step_visitor.visit_program_update_step(program_update_step),
        "program update",
    )?;
    visit_steps_for_session_step(
        media_owner_step_scripts.joybus_mode_script.joybus_mode_steps(),
        &mut media_owner_step_cursor.next_joybus_mode_step_index,
        session_step_index,
        HeadlessGbaLinkedSessionJoybusModeStep::session_step_index,
        &mut |joybus_mode_step| media_owner_step_visitor.visit_joybus_mode_step(joybus_mode_step),
        "JoyBus mode",
    )?;
    visit_steps_for_session_step(
        media_owner_step_scripts
            .joybus_host_transfer_script
            .joybus_host_transfer_steps(),
        &mut media_owner_step_cursor.next_joybus_host_transfer_step_index,
        session_step_index,
        HeadlessGbaLinkedSessionJoybusHostTransferStep::session_step_index,
        &mut |joybus_host_transfer_step| media_owner_step_visitor.visit_joybus_host_transfer_step(joybus_host_transfer_step),
        "JoyBus host-transfer",
    )?;
    visit_steps_for_session_step(
        media_owner_step_scripts
            .joybus_packet_script
            .joybus_packet_steps(),
        &mut media_owner_step_cursor.next_joybus_packet_step_index,
        session_step_index,
        HeadlessGbaLinkedSessionJoybusPacketStep::session_step_index,
        &mut |joybus_packet_step| media_owner_step_visitor.visit_joybus_packet_step(joybus_packet_step),
        "JoyBus packet",
    )?;

    Ok(())
}

fn visit_steps_for_session_step<Step, StepVisitor, SessionStepAccessor>(
    steps: &[Step],
    next_step_index: &mut usize,
    session_step_index: usize,
    session_step_accessor: SessionStepAccessor,
    visit_step: &mut StepVisitor,
    step_kind: &str,
) -> Result<(), DolrusError>
where
    StepVisitor: FnMut(&Step) -> Result<(), DolrusError>,
    SessionStepAccessor: Fn(&Step) -> usize,
{
    while let Some(step) = steps.get(*next_step_index) {
        if session_step_accessor(step) != session_step_index {
            break;
        }

        visit_step(step)?;
        *next_step_index = next_step_index.checked_add(1).ok_or_else(|| {
            DolrusError::new(format!(
                "app-headless {step_kind} owner-step cursor overflowed while visiting session step {session_step_index}"
            ))
        })?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_gba_link::GbaGameBoyPlayerJoybusCommand;

    use super::{
        HeadlessGbaLinkedSessionMediaOwnerStepCursor, HeadlessGbaLinkedSessionMediaOwnerStepScripts, HeadlessGbaLinkedSessionMediaOwnerStepVisitor,
        visit_media_owner_steps_for_session_step,
    };
    use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
        HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
    };
    use crate::headless_gba_linked_session_joybus_host_transfer_script::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep, HeadlessGbaLinkedSessionJoybusHostTransferScript,
    };
    use crate::headless_gba_linked_session_joybus_mode_script::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep, HeadlessGbaLinkedSessionJoybusModeScript,
    };
    use crate::headless_gba_linked_session_joybus_packet_script::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep, HeadlessGbaLinkedSessionJoybusPacketScript,
    };
    use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
    use crate::headless_gba_linked_session_program_update_script::{
        HeadlessGbaLinkedSessionProgramClearStep, HeadlessGbaLinkedSessionProgramLoadStep, HeadlessGbaLinkedSessionProgramUpdateScript,
    };

    #[test]
    fn highest_session_step_index_reflects_the_latest_configured_media_owner_step() {
        let cartridge_save_writeback_script = HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
            .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 1, "C:/captures/step-1.sav"))
            .unwrap();
        let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
            .with_program_update_step(
                HeadlessGbaLinkedSessionProgramLoadStep::new(
                    0,
                    3,
                    HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(vec![0x01, 0x02, 0x03, 0x04]),
                )
                .into(),
            )
            .unwrap();
        let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default();
        let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default();
        let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
            .with_packet_step(HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep::new(0, 2, GbaGameBoyPlayerJoybusCommand::Poll).into())
            .unwrap();
        let media_owner_step_scripts = HeadlessGbaLinkedSessionMediaOwnerStepScripts::new(
            &cartridge_save_writeback_script,
            &program_update_script,
            &joybus_mode_script,
            &joybus_host_transfer_script,
            &joybus_packet_script,
        );

        assert_eq!(media_owner_step_scripts.highest_session_step_index(), Some(3));
    }

    #[test]
    fn visit_media_owner_steps_for_session_step_advances_only_matching_steps() {
        let cartridge_save_writeback_script = HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
            .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(
                1,
                0,
                "C:/captures/console-1-step-0.sav",
            ))
            .unwrap()
            .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(
                0,
                2,
                "C:/captures/console-0-step-2.sav",
            ))
            .unwrap();
        let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
            .with_program_update_step(HeadlessGbaLinkedSessionProgramClearStep::new(0, 0).into())
            .unwrap()
            .with_program_update_step(
                HeadlessGbaLinkedSessionProgramLoadStep::new(1, 2, HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(vec![0xAA, 0xBB]))
                    .into(),
            )
            .unwrap();
        let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default()
            .with_mode_step(HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep::new(1, 2, 0x0040, 0x0030).into())
            .unwrap();
        let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
            .with_host_transfer_step(HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep::new(0, 0, 0x0040, 0x0030, 0x1122_3344).into())
            .unwrap();
        let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
            .with_packet_step(HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep::new(0, 2, GbaGameBoyPlayerJoybusCommand::Transfer).into())
            .unwrap();
        let media_owner_step_scripts = HeadlessGbaLinkedSessionMediaOwnerStepScripts::new(
            &cartridge_save_writeback_script,
            &program_update_script,
            &joybus_mode_script,
            &joybus_host_transfer_script,
            &joybus_packet_script,
        );
        let mut media_owner_step_cursor = HeadlessGbaLinkedSessionMediaOwnerStepCursor::default();
        let mut media_owner_step_visitor = RecordingVisitor::default();

        for session_step_index in 0..=2 {
            visit_media_owner_steps_for_session_step(
                &media_owner_step_scripts,
                &mut media_owner_step_cursor,
                session_step_index,
                &mut media_owner_step_visitor,
            )
            .unwrap();
        }

        assert_eq!(
            media_owner_step_visitor.visited_steps,
            vec![
                "writeback:1:0",
                "program:0:0",
                "host:0:0",
                "writeback:0:2",
                "program:1:2",
                "mode:1:2",
                "packet:0:2",
            ]
        );
    }

    #[derive(Default)]
    struct RecordingVisitor {
        visited_steps: Vec<String>,
    }

    impl HeadlessGbaLinkedSessionMediaOwnerStepVisitor for RecordingVisitor {
        fn visit_writeback_step(
            &mut self,
            writeback_step: &HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
        ) -> Result<(), DolrusError> {
            self.visited_steps
                .push(format!("writeback:{}:{}", writeback_step.console_index(), writeback_step.session_step_index()));
            Ok(())
        }

        fn visit_program_update_step(
            &mut self,
            program_update_step: &crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateStep,
        ) -> Result<(), DolrusError> {
            self.visited_steps.push(format!(
                "program:{}:{}",
                program_update_step.console_index(),
                program_update_step.session_step_index()
            ));
            Ok(())
        }

        fn visit_joybus_mode_step(
            &mut self,
            joybus_mode_step: &crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeStep,
        ) -> Result<(), DolrusError> {
            self.visited_steps
                .push(format!("mode:{}:{}", joybus_mode_step.console_index(), joybus_mode_step.session_step_index()));
            Ok(())
        }

        fn visit_joybus_host_transfer_step(
            &mut self,
            joybus_host_transfer_step: &crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferStep,
        ) -> Result<(), DolrusError> {
            self.visited_steps.push(format!(
                "host:{}:{}",
                joybus_host_transfer_step.console_index(),
                joybus_host_transfer_step.session_step_index()
            ));
            Ok(())
        }

        fn visit_joybus_packet_step(
            &mut self,
            joybus_packet_step: &crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketStep,
        ) -> Result<(), DolrusError> {
            self.visited_steps.push(format!(
                "packet:{}:{}",
                joybus_packet_step.console_index(),
                joybus_packet_step.session_step_index()
            ));
            Ok(())
        }
    }
}
