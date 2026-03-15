#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaPpuStepOutcome {
    frame_start_count: u32,
    hblank_start_count: u32,
    vblank_entry_count: u32,
    vblank_exit_count: u32,
    vcounter_match_count: u32,
}

impl GbaPpuStepOutcome {
    pub const fn frame_start_count(self) -> u32 {
        self.frame_start_count
    }

    pub const fn hblank_start_count(self) -> u32 {
        self.hblank_start_count
    }

    pub const fn vblank_entry_count(self) -> u32 {
        self.vblank_entry_count
    }

    pub const fn vblank_exit_count(self) -> u32 {
        self.vblank_exit_count
    }

    pub const fn vcounter_match_count(self) -> u32 {
        self.vcounter_match_count
    }

    pub fn accumulate(
        &mut self,
        other: Self,
    ) {
        self.frame_start_count += other.frame_start_count;
        self.hblank_start_count += other.hblank_start_count;
        self.vblank_entry_count += other.vblank_entry_count;
        self.vblank_exit_count += other.vblank_exit_count;
        self.vcounter_match_count += other.vcounter_match_count;
    }

    pub(crate) fn record_frame_start(&mut self) {
        self.frame_start_count += 1;
    }

    pub(crate) fn record_hblank_start(&mut self) {
        self.hblank_start_count += 1;
    }

    pub(crate) fn record_vblank_entry(&mut self) {
        self.vblank_entry_count += 1;
    }

    pub(crate) fn record_vblank_exit(&mut self) {
        self.vblank_exit_count += 1;
    }

    pub(crate) fn record_vcounter_match(&mut self) {
        self.vcounter_match_count += 1;
    }
}
