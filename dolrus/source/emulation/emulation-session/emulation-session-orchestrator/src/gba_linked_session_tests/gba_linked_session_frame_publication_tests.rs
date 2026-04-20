use super::gba_linked_session_test_support::*;

#[test]
fn step_surfaces_completed_frame_events_for_attached_gbas() {
    std::thread::Builder::new()
        .name("emulation-session-frame-publication-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(46);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

            let step_outcome = session.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

            assert_eq!(
                step_outcome.completed_frame_events(),
                &[
                    GbaLinkedSessionCompletedFrameEvent::new(ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance), 1, FrameIndex(0),),
                    GbaLinkedSessionCompletedFrameEvent::new(ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance), 1, FrameIndex(0),),
                ]
            );
            assert_eq!(step_outcome.completed_frame_publications().len(), 2);
            assert_eq!(
                step_outcome.completed_frame_publications()[0].console_handle(),
                ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
            );
            assert_eq!(step_outcome.completed_frame_publications()[0].completed_frame_handoff_count(), 1);
            assert_eq!(
                step_outcome.completed_frame_publications()[0]
                    .completed_frame()
                    .frame_index(),
                FrameIndex(0)
            );
            assert_eq!(
                step_outcome.completed_frame_publications()[0]
                    .completed_frame()
                    .visible_frame()
                    .captured_scanline_count(),
                160
            );
            assert_eq!(
                step_outcome.completed_frame_publications()[0].completed_frame(),
                session.machine(0).unwrap().completed_frame().unwrap()
            );
            assert_eq!(
                step_outcome.completed_frame_publications()[1].console_handle(),
                ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
            );
            assert_eq!(step_outcome.completed_frame_publications()[1].completed_frame_handoff_count(), 1);
            assert_eq!(
                step_outcome.completed_frame_publications()[1]
                    .completed_frame()
                    .frame_index(),
                FrameIndex(0)
            );
            assert_eq!(
                step_outcome.completed_frame_publications()[1]
                    .completed_frame()
                    .visible_frame()
                    .captured_scanline_count(),
                160
            );
            assert_eq!(
                step_outcome.completed_frame_publications()[1].completed_frame(),
                session.machine(1).unwrap().completed_frame().unwrap()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_reports_latest_completed_frame_index_when_one_step_crosses_multiple_frames() {
    std::thread::Builder::new()
        .name("emulation-session-multi-frame-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(47);
            let mut session = GbaLinkedSession::new(session_id, 1).unwrap();

            let step_outcome = session
                .step(GBA_PPU_SCANLINE_CYCLE_COUNT * (160 + 68 + 160))
                .unwrap();

            assert_eq!(
                step_outcome.completed_frame_events(),
                &[GbaLinkedSessionCompletedFrameEvent::new(
                    ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance),
                    2,
                    FrameIndex(1),
                )]
            );
            assert_eq!(
                step_outcome
                    .machine_step_outcome(0)
                    .unwrap()
                    .completed_frame_handoff_count(),
                2
            );
            assert_eq!(step_outcome.completed_frame_publications().len(), 1);
            assert_eq!(
                step_outcome.completed_frame_publications()[0].console_handle(),
                ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
            );
            assert_eq!(step_outcome.completed_frame_publications()[0].completed_frame_handoff_count(), 2);
            assert_eq!(
                step_outcome.completed_frame_publications()[0]
                    .completed_frame()
                    .frame_index(),
                FrameIndex(1)
            );
            assert_eq!(
                step_outcome.completed_frame_publications()[0]
                    .completed_frame()
                    .visible_frame()
                    .captured_scanline_count(),
                160
            );
            assert_eq!(
                step_outcome.completed_frame_publications()[0].completed_frame(),
                session.machine(0).unwrap().completed_frame().unwrap()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
