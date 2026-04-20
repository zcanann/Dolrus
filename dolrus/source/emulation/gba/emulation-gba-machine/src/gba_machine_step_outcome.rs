use common_types::FrameIndex;
use emulation_gba_audio::GbaAudioTimerStepOutcome;
use emulation_gba_ppu::GbaPpuStepOutcome;
use emulation_gba_serial::GbaSerialStepOutcome;
use emulation_gba_timers::GbaTimerStepOutcome;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineStepOutcome {
    audio_step_outcome: GbaAudioTimerStepOutcome,
    completed_frame_handoff_count: u32,
    executed_arm7tdmi_instruction_count: u32,
    hblank_dma_activation_count: u32,
    latest_completed_frame_index: Option<FrameIndex>,
    ppu_step_outcome: GbaPpuStepOutcome,
    serial_step_outcome: GbaSerialStepOutcome,
    serviced_dma_transfer_count: u32,
    special_dma_activation_count: u32,
    timer_step_outcome: GbaTimerStepOutcome,
    vblank_dma_activation_count: u32,
}

impl GbaMachineStepOutcome {
    pub fn reset(&mut self) {
        self.audio_step_outcome.reset();
        self.completed_frame_handoff_count = 0;
        self.executed_arm7tdmi_instruction_count = 0;
        self.hblank_dma_activation_count = 0;
        self.latest_completed_frame_index = None;
        self.ppu_step_outcome = GbaPpuStepOutcome::default();
        self.serial_step_outcome = GbaSerialStepOutcome::default();
        self.serviced_dma_transfer_count = 0;
        self.special_dma_activation_count = 0;
        self.timer_step_outcome.reset();
        self.vblank_dma_activation_count = 0;
    }

    pub fn new(
        ppu_step_outcome: GbaPpuStepOutcome,
        timer_step_outcome: GbaTimerStepOutcome,
        audio_step_outcome: GbaAudioTimerStepOutcome,
        serial_step_outcome: GbaSerialStepOutcome,
    ) -> Self {
        Self {
            audio_step_outcome,
            completed_frame_handoff_count: 0,
            executed_arm7tdmi_instruction_count: 0,
            hblank_dma_activation_count: 0,
            latest_completed_frame_index: None,
            ppu_step_outcome,
            serial_step_outcome,
            serviced_dma_transfer_count: 0,
            special_dma_activation_count: 0,
            timer_step_outcome,
            vblank_dma_activation_count: 0,
        }
    }

    pub const fn audio_step_outcome(&self) -> &GbaAudioTimerStepOutcome {
        &self.audio_step_outcome
    }

    pub const fn completed_frame_handoff_count(&self) -> u32 {
        self.completed_frame_handoff_count
    }

    pub const fn executed_arm7tdmi_instruction_count(&self) -> u32 {
        self.executed_arm7tdmi_instruction_count
    }

    pub const fn hblank_dma_activation_count(&self) -> u32 {
        self.hblank_dma_activation_count
    }

    pub const fn latest_completed_frame_index(&self) -> Option<FrameIndex> {
        self.latest_completed_frame_index
    }

    pub const fn ppu_step_outcome(&self) -> &GbaPpuStepOutcome {
        &self.ppu_step_outcome
    }

    pub const fn serial_step_outcome(&self) -> &GbaSerialStepOutcome {
        &self.serial_step_outcome
    }

    pub const fn serviced_dma_transfer_count(&self) -> u32 {
        self.serviced_dma_transfer_count
    }

    pub const fn special_dma_activation_count(&self) -> u32 {
        self.special_dma_activation_count
    }

    pub const fn timer_step_outcome(&self) -> &GbaTimerStepOutcome {
        &self.timer_step_outcome
    }

    pub const fn vblank_dma_activation_count(&self) -> u32 {
        self.vblank_dma_activation_count
    }

    pub(crate) fn timer_and_audio_step_outcomes_mut(&mut self) -> (&mut GbaTimerStepOutcome, &mut GbaAudioTimerStepOutcome) {
        (&mut self.timer_step_outcome, &mut self.audio_step_outcome)
    }

    pub(crate) fn set_ppu_step_outcome(
        &mut self,
        ppu_step_outcome: GbaPpuStepOutcome,
    ) {
        self.ppu_step_outcome = ppu_step_outcome;
    }

    pub(crate) fn set_serial_step_outcome(
        &mut self,
        serial_step_outcome: GbaSerialStepOutcome,
    ) {
        self.serial_step_outcome = serial_step_outcome;
    }

    pub(crate) fn record_completed_frame_handoffs(
        &mut self,
        completed_frame_handoff_count: u32,
        latest_completed_frame_index: FrameIndex,
    ) {
        self.completed_frame_handoff_count += completed_frame_handoff_count;
        self.latest_completed_frame_index = Some(latest_completed_frame_index);
    }

    pub(crate) fn record_executed_arm7tdmi_instructions(
        &mut self,
        executed_arm7tdmi_instruction_count: u32,
    ) {
        self.executed_arm7tdmi_instruction_count += executed_arm7tdmi_instruction_count;
    }

    pub(crate) fn record_hblank_dma_activation(&mut self) {
        self.hblank_dma_activation_count += 1;
    }

    pub(crate) fn record_serviced_dma_transfers(
        &mut self,
        serviced_dma_transfer_count: u32,
    ) {
        self.serviced_dma_transfer_count += serviced_dma_transfer_count;
    }

    pub(crate) fn record_special_dma_activation(&mut self) {
        self.special_dma_activation_count += 1;
    }

    pub(crate) fn record_vblank_dma_activation(&mut self) {
        self.vblank_dma_activation_count += 1;
    }

    pub fn record_serial_transfer_ready_post_event_cycle_count(
        &mut self,
        remaining_cycles_after_transfer_ready: u32,
    ) {
        self.serial_step_outcome
            .record_transfer_ready_to_finish(remaining_cycles_after_transfer_ready);
    }
}
