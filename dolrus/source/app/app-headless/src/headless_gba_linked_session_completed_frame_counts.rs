use emulation_session_orchestrator::GbaLinkedSessionCompletedFramePublication;

pub(crate) fn total_completed_frame_handoff_count(completed_frame_publications: &[GbaLinkedSessionCompletedFramePublication]) -> usize {
    completed_frame_publications
        .iter()
        .fold(0usize, |handoff_count, completed_frame_publication| {
            handoff_count.saturating_add(handoff_count_as_usize(completed_frame_publication))
        })
}

pub(crate) fn earliest_completed_frame_index(completed_frame_publications: &[GbaLinkedSessionCompletedFramePublication]) -> Option<u64> {
    completed_frame_publications
        .iter()
        .map(earliest_publication_frame_index)
        .min()
}

pub(crate) fn latest_completed_frame_index(completed_frame_publications: &[GbaLinkedSessionCompletedFramePublication]) -> Option<u64> {
    completed_frame_publications
        .iter()
        .map(|completed_frame_publication| completed_frame_publication.completed_frame().frame_index().0)
        .max()
}

fn earliest_publication_frame_index(completed_frame_publication: &GbaLinkedSessionCompletedFramePublication) -> u64 {
    completed_frame_publication
        .completed_frame()
        .frame_index()
        .0
        .saturating_sub(u64::from(
            completed_frame_publication
                .completed_frame_handoff_count()
                .saturating_sub(1),
        ))
}

fn handoff_count_as_usize(completed_frame_publication: &GbaLinkedSessionCompletedFramePublication) -> usize {
    match usize::try_from(completed_frame_publication.completed_frame_handoff_count()) {
        Ok(handoff_count) => handoff_count,
        Err(_) => usize::MAX,
    }
}
