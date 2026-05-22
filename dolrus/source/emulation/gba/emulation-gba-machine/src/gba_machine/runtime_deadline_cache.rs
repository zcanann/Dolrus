use common_errors::DolrusError;

use super::{GbaMachine, mmio_ownership::GbaMachineOwnedMmioHalfwordKind};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub(super) enum GbaMachineRuntimeDeadlineSource {
    Ppu = GbaMachineRuntimeDeadlineCache::PPU_BIT,
    Audio = GbaMachineRuntimeDeadlineCache::AUDIO_BIT,
    Timer = GbaMachineRuntimeDeadlineCache::TIMER_BIT,
    Serial = GbaMachineRuntimeDeadlineCache::SERIAL_BIT,
    IrqDelay = GbaMachineRuntimeDeadlineCache::IRQ_DELAY_BIT,
    AudioMmioReplay = GbaMachineRuntimeDeadlineCache::AUDIO_MMIO_REPLAY_BIT,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineRuntimeDeadlineBoundaryCacheEntry {
    Uncached,
    NoBoundary,
    Boundary { cycle_count: u32, source_bitmask: u8 },
}

impl GbaMachineRuntimeDeadlineBoundaryCacheEntry {
    pub(super) const fn from_boundary(boundary: Option<(u32, u8)>) -> Self {
        match boundary {
            Some((cycle_count, source_bitmask)) => Self::Boundary { cycle_count, source_bitmask },
            None => Self::NoBoundary,
        }
    }

    pub(super) const fn boundary(self) -> Option<(u32, u8)> {
        match self {
            Self::Uncached | Self::NoBoundary => None,
            Self::Boundary { cycle_count, source_bitmask } => Some((cycle_count, source_bitmask)),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineRuntimeDeadlineCache {
    valid_sources_bitmask: u8,
    armed_sources_bitmask: u8,
    eventful_boundary_valid: bool,
    eventful_boundary_armed_sources_bitmask: u8,
    eventful_boundary_cycle_count: u32,
    non_low_power_scheduler_boundary_valid: bool,
    non_low_power_scheduler_boundary_armed_sources_bitmask: u8,
    non_low_power_scheduler_boundary_cycle_count: u32,
    ppu_cycle_count: u32,
    audio_cycle_count: u32,
    timer_cycle_count: u32,
    serial_cycle_count: u32,
    irq_delay_cycle_count: u32,
    audio_mmio_replay_cycle_count: u32,
}

impl GbaMachineRuntimeDeadlineCache {
    const PPU_BIT: u8 = 1 << 0;
    const AUDIO_BIT: u8 = 1 << 1;
    const TIMER_BIT: u8 = 1 << 2;
    const SERIAL_BIT: u8 = 1 << 3;
    const IRQ_DELAY_BIT: u8 = 1 << 4;
    const AUDIO_MMIO_REPLAY_BIT: u8 = 1 << 5;

    const EVENTFUL_RUNTIME_STEP_SOURCES_BITMASK: u8 = Self::PPU_BIT | Self::AUDIO_BIT | Self::TIMER_BIT | Self::SERIAL_BIT;
    const EVENTLESS_ADVANCEABLE_SOURCES_BITMASK: u8 = Self::PPU_BIT | Self::AUDIO_BIT | Self::TIMER_BIT;
    const NON_LOW_POWER_SCHEDULER_SOURCES_BITMASK: u8 = Self::EVENTFUL_RUNTIME_STEP_SOURCES_BITMASK | Self::IRQ_DELAY_BIT | Self::AUDIO_MMIO_REPLAY_BIT;

    pub(super) fn invalidate_all(&mut self) {
        self.valid_sources_bitmask = 0;
        self.armed_sources_bitmask = 0;
        self.invalidate_eventful_boundary();
        self.invalidate_non_low_power_scheduler_boundary();
    }

    pub(super) fn invalidate_eventful_runtime_step_sources(&mut self) {
        self.invalidate_sources_bitmask(Self::EVENTFUL_RUNTIME_STEP_SOURCES_BITMASK);
    }

    pub(super) fn invalidate_audio_source(&mut self) {
        self.invalidate_source(GbaMachineRuntimeDeadlineSource::Audio);
    }

    pub(super) fn invalidate_irq_delay_source(&mut self) {
        self.invalidate_source(GbaMachineRuntimeDeadlineSource::IrqDelay);
    }

    pub(super) fn invalidate_audio_mmio_replay_source(&mut self) {
        self.invalidate_source(GbaMachineRuntimeDeadlineSource::AudioMmioReplay);
    }

    pub(super) fn consume_exact_boundary_cycle(
        &mut self,
        serviced_eventful_sources_bitmask: u8,
    ) {
        self.consume_runtime_hardware_chunk_cycles(1, serviced_eventful_sources_bitmask);
    }

    pub(super) fn consume_runtime_hardware_chunk_cycles(
        &mut self,
        elapsed_cycles: u32,
        serviced_eventful_sources_bitmask: u8,
    ) {
        let invalidated_sources_bitmask = serviced_eventful_sources_bitmask | Self::SERIAL_BIT;
        let preserved_eventful_boundary = self.consumed_eventful_boundary_cache(elapsed_cycles, invalidated_sources_bitmask);
        let preserved_scheduler_boundary = self.consumed_non_low_power_scheduler_boundary_cache(elapsed_cycles, invalidated_sources_bitmask);

        self.consume_cycles_bitmask(Self::EVENTLESS_ADVANCEABLE_SOURCES_BITMASK, elapsed_cycles);
        self.invalidate_sources_bitmask(invalidated_sources_bitmask);
        self.restore_consumed_boundary_caches(preserved_eventful_boundary, preserved_scheduler_boundary);
    }

    pub(super) fn invalidate_source(
        &mut self,
        source: GbaMachineRuntimeDeadlineSource,
    ) {
        self.invalidate_sources_bitmask(source.bitmask());
    }

    pub(super) fn invalidate_sources_for_mmio_store(
        &mut self,
        register_kind: Option<GbaMachineOwnedMmioHalfwordKind>,
        touches_interrupt_control: bool,
    ) {
        match register_kind {
            Some(GbaMachineOwnedMmioHalfwordKind::Audio) => self.invalidate_source(GbaMachineRuntimeDeadlineSource::Audio),
            Some(GbaMachineOwnedMmioHalfwordKind::Ppu) => self.invalidate_source(GbaMachineRuntimeDeadlineSource::Ppu),
            Some(GbaMachineOwnedMmioHalfwordKind::Serial) => self.invalidate_source(GbaMachineRuntimeDeadlineSource::Serial),
            Some(GbaMachineOwnedMmioHalfwordKind::Timer) => self.invalidate_source(GbaMachineRuntimeDeadlineSource::Timer),
            Some(GbaMachineOwnedMmioHalfwordKind::Dma | GbaMachineOwnedMmioHalfwordKind::Input) | None => {}
        }

        if register_kind.is_some() || touches_interrupt_control {
            self.invalidate_irq_delay_source();
        }
    }

    pub(super) fn consume_eventless_advanceable_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) {
        if elapsed_cycles == 0 {
            return;
        }

        let preserved_eventful_boundary = self.consumed_eventful_boundary_cache(elapsed_cycles, 0);
        let preserved_scheduler_boundary = self.consumed_non_low_power_scheduler_boundary_cache(elapsed_cycles, 0);

        self.consume_cycles_bitmask(Self::EVENTLESS_ADVANCEABLE_SOURCES_BITMASK, elapsed_cycles);
        if let Some(preserved_eventful_boundary) = preserved_eventful_boundary {
            self.set_eventful_boundary(Some(preserved_eventful_boundary));
        } else {
            self.invalidate_eventful_boundary();
        }
        if let Some(preserved_scheduler_boundary) = preserved_scheduler_boundary {
            self.set_non_low_power_scheduler_boundary(Some(preserved_scheduler_boundary));
        }
    }

    pub(super) fn is_valid(
        self,
        source: GbaMachineRuntimeDeadlineSource,
    ) -> bool {
        self.valid_sources_bitmask & source.bitmask() != 0
    }

    pub(super) fn cycle_count(
        self,
        source: GbaMachineRuntimeDeadlineSource,
    ) -> Option<u32> {
        if self.armed_sources_bitmask & source.bitmask() == 0 {
            return None;
        }

        Some(match source {
            GbaMachineRuntimeDeadlineSource::Ppu => self.ppu_cycle_count,
            GbaMachineRuntimeDeadlineSource::Audio => self.audio_cycle_count,
            GbaMachineRuntimeDeadlineSource::Timer => self.timer_cycle_count,
            GbaMachineRuntimeDeadlineSource::Serial => self.serial_cycle_count,
            GbaMachineRuntimeDeadlineSource::IrqDelay => self.irq_delay_cycle_count,
            GbaMachineRuntimeDeadlineSource::AudioMmioReplay => self.audio_mmio_replay_cycle_count,
        })
    }

    pub(super) fn cached_eventful_boundary(self) -> GbaMachineRuntimeDeadlineBoundaryCacheEntry {
        if !self.eventful_boundary_valid {
            return GbaMachineRuntimeDeadlineBoundaryCacheEntry::Uncached;
        }

        GbaMachineRuntimeDeadlineBoundaryCacheEntry::from_boundary(
            (self.eventful_boundary_armed_sources_bitmask != 0).then_some((self.eventful_boundary_cycle_count, self.eventful_boundary_armed_sources_bitmask)),
        )
    }

    pub(super) fn cached_non_low_power_scheduler_boundary(self) -> GbaMachineRuntimeDeadlineBoundaryCacheEntry {
        if !self.non_low_power_scheduler_boundary_valid {
            return GbaMachineRuntimeDeadlineBoundaryCacheEntry::Uncached;
        }

        GbaMachineRuntimeDeadlineBoundaryCacheEntry::from_boundary((self.non_low_power_scheduler_boundary_armed_sources_bitmask != 0).then_some((
            self.non_low_power_scheduler_boundary_cycle_count,
            self.non_low_power_scheduler_boundary_armed_sources_bitmask,
        )))
    }

    pub(super) fn set_eventful_boundary(
        &mut self,
        boundary: Option<(u32, u8)>,
    ) {
        self.eventful_boundary_valid = true;
        if let Some((cycle_count, source_bitmask)) = boundary {
            self.eventful_boundary_cycle_count = cycle_count;
            self.eventful_boundary_armed_sources_bitmask = source_bitmask;
        } else {
            self.eventful_boundary_cycle_count = 0;
            self.eventful_boundary_armed_sources_bitmask = 0;
        }
    }

    pub(super) fn set_non_low_power_scheduler_boundary(
        &mut self,
        boundary: Option<(u32, u8)>,
    ) {
        self.non_low_power_scheduler_boundary_valid = true;
        if let Some((cycle_count, source_bitmask)) = boundary {
            self.non_low_power_scheduler_boundary_cycle_count = cycle_count;
            self.non_low_power_scheduler_boundary_armed_sources_bitmask = source_bitmask;
        } else {
            self.non_low_power_scheduler_boundary_cycle_count = 0;
            self.non_low_power_scheduler_boundary_armed_sources_bitmask = 0;
        }
    }

    fn invalidate_sources_bitmask(
        &mut self,
        bitmask: u8,
    ) {
        self.valid_sources_bitmask &= !bitmask;
        self.armed_sources_bitmask &= !bitmask;
        if bitmask & Self::EVENTFUL_RUNTIME_STEP_SOURCES_BITMASK != 0 {
            self.invalidate_eventful_boundary();
        }
        if bitmask & Self::NON_LOW_POWER_SCHEDULER_SOURCES_BITMASK != 0 {
            self.invalidate_non_low_power_scheduler_boundary();
        }
    }

    fn invalidate_eventful_boundary(&mut self) {
        self.eventful_boundary_valid = false;
        self.eventful_boundary_armed_sources_bitmask = 0;
    }

    fn invalidate_non_low_power_scheduler_boundary(&mut self) {
        self.non_low_power_scheduler_boundary_valid = false;
        self.non_low_power_scheduler_boundary_armed_sources_bitmask = 0;
    }

    fn consume_cycles_bitmask(
        &mut self,
        bitmask: u8,
        elapsed_cycles: u32,
    ) {
        if bitmask & Self::PPU_BIT != 0 {
            self.consume_source_cycles_if_armed(GbaMachineRuntimeDeadlineSource::Ppu, elapsed_cycles);
        }
        if bitmask & Self::AUDIO_BIT != 0 {
            self.consume_source_cycles_if_armed(GbaMachineRuntimeDeadlineSource::Audio, elapsed_cycles);
        }
        if bitmask & Self::TIMER_BIT != 0 {
            self.consume_source_cycles_if_armed(GbaMachineRuntimeDeadlineSource::Timer, elapsed_cycles);
        }
        if bitmask & Self::SERIAL_BIT != 0 {
            self.consume_source_cycles_if_armed(GbaMachineRuntimeDeadlineSource::Serial, elapsed_cycles);
        }
        if bitmask & Self::IRQ_DELAY_BIT != 0 {
            self.consume_source_cycles_if_armed(GbaMachineRuntimeDeadlineSource::IrqDelay, elapsed_cycles);
        }
        if bitmask & Self::AUDIO_MMIO_REPLAY_BIT != 0 {
            self.consume_source_cycles_if_armed(GbaMachineRuntimeDeadlineSource::AudioMmioReplay, elapsed_cycles);
        }
    }

    fn consumed_eventful_boundary_cache(
        self,
        elapsed_cycles: u32,
        invalidated_sources_bitmask: u8,
    ) -> Option<(u32, u8)> {
        Self::consumed_boundary_cache(
            self.eventful_boundary_valid,
            self.eventful_boundary_cycle_count,
            self.eventful_boundary_armed_sources_bitmask,
            elapsed_cycles,
            invalidated_sources_bitmask,
        )
    }

    fn consumed_non_low_power_scheduler_boundary_cache(
        self,
        elapsed_cycles: u32,
        invalidated_sources_bitmask: u8,
    ) -> Option<(u32, u8)> {
        Self::consumed_boundary_cache(
            self.non_low_power_scheduler_boundary_valid,
            self.non_low_power_scheduler_boundary_cycle_count,
            self.non_low_power_scheduler_boundary_armed_sources_bitmask,
            elapsed_cycles,
            invalidated_sources_bitmask,
        )
    }

    fn consumed_boundary_cache(
        boundary_valid: bool,
        boundary_cycle_count: u32,
        boundary_sources_bitmask: u8,
        elapsed_cycles: u32,
        invalidated_sources_bitmask: u8,
    ) -> Option<(u32, u8)> {
        if !boundary_valid || boundary_sources_bitmask == 0 {
            return None;
        }
        if boundary_sources_bitmask & invalidated_sources_bitmask != 0 {
            return None;
        }
        if boundary_sources_bitmask & !Self::EVENTLESS_ADVANCEABLE_SOURCES_BITMASK != 0 {
            return None;
        }

        Some((boundary_cycle_count.saturating_sub(elapsed_cycles), boundary_sources_bitmask))
    }

    fn restore_consumed_boundary_caches(
        &mut self,
        eventful_boundary: Option<(u32, u8)>,
        non_low_power_scheduler_boundary: Option<(u32, u8)>,
    ) {
        if let Some(eventful_boundary) = eventful_boundary {
            self.set_eventful_boundary(Some(eventful_boundary));
        }
        if let Some(non_low_power_scheduler_boundary) = non_low_power_scheduler_boundary {
            self.set_non_low_power_scheduler_boundary(Some(non_low_power_scheduler_boundary));
        }
    }

    fn consume_source_cycles_if_armed(
        &mut self,
        source: GbaMachineRuntimeDeadlineSource,
        elapsed_cycles: u32,
    ) {
        let source_bitmask = source.bitmask();
        if self.valid_sources_bitmask & source_bitmask == 0 || self.armed_sources_bitmask & source_bitmask == 0 {
            return;
        }

        let consumed_cycle_count = match source {
            GbaMachineRuntimeDeadlineSource::Ppu => &mut self.ppu_cycle_count,
            GbaMachineRuntimeDeadlineSource::Audio => &mut self.audio_cycle_count,
            GbaMachineRuntimeDeadlineSource::Timer => &mut self.timer_cycle_count,
            GbaMachineRuntimeDeadlineSource::Serial => &mut self.serial_cycle_count,
            GbaMachineRuntimeDeadlineSource::IrqDelay => &mut self.irq_delay_cycle_count,
            GbaMachineRuntimeDeadlineSource::AudioMmioReplay => &mut self.audio_mmio_replay_cycle_count,
        };
        *consumed_cycle_count = consumed_cycle_count.saturating_sub(elapsed_cycles);
    }

    fn set_cycle_count(
        &mut self,
        source: GbaMachineRuntimeDeadlineSource,
        cycle_count: Option<u32>,
    ) {
        let source_bitmask = source.bitmask();
        if self.is_valid(source) && self.cycle_count(source) == cycle_count {
            return;
        }

        self.valid_sources_bitmask |= source_bitmask;
        if source_bitmask & Self::EVENTFUL_RUNTIME_STEP_SOURCES_BITMASK != 0 {
            self.invalidate_eventful_boundary();
        }
        if source_bitmask & Self::NON_LOW_POWER_SCHEDULER_SOURCES_BITMASK != 0 {
            self.invalidate_non_low_power_scheduler_boundary();
        }

        match cycle_count {
            Some(cycle_count) => {
                self.armed_sources_bitmask |= source_bitmask;
                match source {
                    GbaMachineRuntimeDeadlineSource::Ppu => self.ppu_cycle_count = cycle_count,
                    GbaMachineRuntimeDeadlineSource::Audio => self.audio_cycle_count = cycle_count,
                    GbaMachineRuntimeDeadlineSource::Timer => self.timer_cycle_count = cycle_count,
                    GbaMachineRuntimeDeadlineSource::Serial => self.serial_cycle_count = cycle_count,
                    GbaMachineRuntimeDeadlineSource::IrqDelay => self.irq_delay_cycle_count = cycle_count,
                    GbaMachineRuntimeDeadlineSource::AudioMmioReplay => self.audio_mmio_replay_cycle_count = cycle_count,
                }
            }
            None => {
                self.armed_sources_bitmask &= !source_bitmask;
            }
        }
    }
}

impl GbaMachineRuntimeDeadlineSource {
    #[inline(always)]
    pub(super) const fn bitmask(self) -> u8 {
        self as u8
    }
}

impl GbaMachine {
    pub(super) fn invalidate_all_runtime_deadlines(&mut self) {
        self.runtime_deadline_cache.invalidate_all();
    }

    pub(super) fn invalidate_eventful_runtime_step_deadlines(&mut self) {
        self.runtime_deadline_cache
            .invalidate_eventful_runtime_step_sources();
    }

    pub(super) fn invalidate_runtime_audio_deadline(&mut self) {
        self.runtime_deadline_cache.invalidate_audio_source();
    }

    pub(super) fn invalidate_runtime_irq_deadline(&mut self) {
        self.runtime_deadline_cache.invalidate_irq_delay_source();
    }

    pub(super) fn invalidate_runtime_audio_mmio_replay_deadline(&mut self) {
        self.runtime_deadline_cache
            .invalidate_audio_mmio_replay_source();
    }

    pub(super) fn consume_exact_runtime_boundary_cycle(
        &mut self,
        serviced_eventful_sources_bitmask: u8,
    ) {
        self.runtime_deadline_cache
            .consume_exact_boundary_cycle(serviced_eventful_sources_bitmask);
    }

    pub(super) fn consume_runtime_hardware_chunk_deadline_cycles(
        &mut self,
        elapsed_cycles: u32,
        serviced_eventful_sources_bitmask: u8,
    ) {
        self.runtime_deadline_cache
            .consume_runtime_hardware_chunk_cycles(elapsed_cycles, serviced_eventful_sources_bitmask);
    }

    pub(super) fn consume_eventless_runtime_deadline_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) {
        self.runtime_deadline_cache
            .consume_eventless_advanceable_cycles(elapsed_cycles);
    }

    pub(super) fn cached_runtime_deadline_cycle_count(
        &mut self,
        source: GbaMachineRuntimeDeadlineSource,
    ) -> Result<Option<u32>, DolrusError> {
        if self.runtime_deadline_cache.is_valid(source) {
            return Ok(self.runtime_deadline_cache.cycle_count(source));
        }

        self.refreshed_runtime_deadline_cycle_count(source)
    }

    pub(super) fn refreshed_runtime_deadline_cycle_count(
        &mut self,
        source: GbaMachineRuntimeDeadlineSource,
    ) -> Result<Option<u32>, DolrusError> {
        let cycle_count = match source {
            GbaMachineRuntimeDeadlineSource::Ppu => Some(self.ppu_controller.cycles_until_next_phase_edge()),
            GbaMachineRuntimeDeadlineSource::Audio => Some(self.audio_controller.cycles_until_next_eventless_boundary()),
            GbaMachineRuntimeDeadlineSource::Timer => self.timer_controller.cycles_until_next_eventless_boundary(),
            GbaMachineRuntimeDeadlineSource::Serial => self
                .serial_controller
                .cycles_until_next_eventless_boundary_from_local_state(),
            GbaMachineRuntimeDeadlineSource::IrqDelay => self.arm7tdmi_irq_entry_delay_remaining_cycles,
            GbaMachineRuntimeDeadlineSource::AudioMmioReplay => self.arm7tdmi_audio_mmio_replay_overrun.as_ref().map(|_| 0),
        };
        self.runtime_deadline_cache.set_cycle_count(source, cycle_count);
        Ok(cycle_count)
    }

    pub(super) fn cached_eventful_runtime_boundary(&self) -> GbaMachineRuntimeDeadlineBoundaryCacheEntry {
        self.runtime_deadline_cache.cached_eventful_boundary()
    }

    pub(super) fn cached_non_low_power_scheduler_runtime_boundary(&self) -> GbaMachineRuntimeDeadlineBoundaryCacheEntry {
        self.runtime_deadline_cache
            .cached_non_low_power_scheduler_boundary()
    }

    pub(super) fn set_cached_eventful_runtime_boundary(
        &mut self,
        boundary: Option<(u32, u8)>,
    ) {
        self.runtime_deadline_cache.set_eventful_boundary(boundary);
    }

    pub(super) fn set_cached_non_low_power_scheduler_runtime_boundary(
        &mut self,
        boundary: Option<(u32, u8)>,
    ) {
        self.runtime_deadline_cache
            .set_non_low_power_scheduler_boundary(boundary);
    }
}

pub(super) fn invalidate_runtime_deadlines_for_mmio_store(
    runtime_deadline_cache: &mut GbaMachineRuntimeDeadlineCache,
    register_kind: Option<GbaMachineOwnedMmioHalfwordKind>,
    touches_interrupt_control: bool,
) {
    runtime_deadline_cache.invalidate_sources_for_mmio_store(register_kind, touches_interrupt_control);
}

#[cfg(test)]
mod tests {
    use super::{GbaMachineRuntimeDeadlineBoundaryCacheEntry, GbaMachineRuntimeDeadlineCache, GbaMachineRuntimeDeadlineSource};

    #[test]
    fn cache_preserves_distinct_none_and_zero_cycle_states() {
        let mut cache = GbaMachineRuntimeDeadlineCache::default();
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Audio, None);
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Ppu, Some(0));

        assert!(cache.is_valid(GbaMachineRuntimeDeadlineSource::Audio));
        assert_eq!(cache.cycle_count(GbaMachineRuntimeDeadlineSource::Audio), None);
        assert!(cache.is_valid(GbaMachineRuntimeDeadlineSource::Ppu));
        assert_eq!(cache.cycle_count(GbaMachineRuntimeDeadlineSource::Ppu), Some(0));
    }

    #[test]
    fn eventless_consumption_only_updates_advanceable_sources() {
        let mut cache = GbaMachineRuntimeDeadlineCache::default();
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Ppu, Some(12));
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Audio, Some(7));
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Timer, Some(4));
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Serial, Some(1));
        cache.consume_eventless_advanceable_cycles(3);

        assert_eq!(cache.cycle_count(GbaMachineRuntimeDeadlineSource::Ppu), Some(9));
        assert_eq!(cache.cycle_count(GbaMachineRuntimeDeadlineSource::Audio), Some(4));
        assert_eq!(cache.cycle_count(GbaMachineRuntimeDeadlineSource::Timer), Some(1));
        assert_eq!(cache.cycle_count(GbaMachineRuntimeDeadlineSource::Serial), Some(1));
    }

    #[test]
    fn eventless_consumption_preserves_advanceable_boundary_caches() {
        let mut cache = GbaMachineRuntimeDeadlineCache::default();
        let timer_source_bitmask = GbaMachineRuntimeDeadlineSource::Timer.bitmask();
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Ppu, Some(12));
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Audio, Some(7));
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Timer, Some(4));
        cache.set_eventful_boundary(Some((4, timer_source_bitmask)));
        cache.set_non_low_power_scheduler_boundary(Some((4, timer_source_bitmask)));

        cache.consume_eventless_advanceable_cycles(3);

        assert_eq!(
            cache.cached_eventful_boundary(),
            GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
                cycle_count: 1,
                source_bitmask: timer_source_bitmask
            }
        );
        assert_eq!(
            cache.cached_non_low_power_scheduler_boundary(),
            GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
                cycle_count: 1,
                source_bitmask: timer_source_bitmask
            }
        );
    }

    #[test]
    fn eventless_consumption_drops_non_advanceable_boundary_cache() {
        let mut cache = GbaMachineRuntimeDeadlineCache::default();
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Serial, Some(7));
        cache.set_eventful_boundary(Some((7, GbaMachineRuntimeDeadlineSource::Serial.bitmask())));

        cache.consume_eventless_advanceable_cycles(3);

        assert_eq!(cache.cached_eventful_boundary(), GbaMachineRuntimeDeadlineBoundaryCacheEntry::Uncached);
    }

    #[test]
    fn runtime_hardware_chunk_consumption_preserves_unserviced_boundary_cache() {
        let mut cache = GbaMachineRuntimeDeadlineCache::default();
        let ppu_source_bitmask = GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Ppu, Some(12));
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Audio, Some(3));
        cache.set_eventful_boundary(Some((12, ppu_source_bitmask)));
        cache.set_non_low_power_scheduler_boundary(Some((12, ppu_source_bitmask)));

        cache.consume_runtime_hardware_chunk_cycles(3, GbaMachineRuntimeDeadlineSource::Audio.bitmask());

        assert_eq!(cache.cycle_count(GbaMachineRuntimeDeadlineSource::Ppu), Some(9));
        assert!(!cache.is_valid(GbaMachineRuntimeDeadlineSource::Audio));
        assert_eq!(
            cache.cached_eventful_boundary(),
            GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
                cycle_count: 9,
                source_bitmask: ppu_source_bitmask
            }
        );
        assert_eq!(
            cache.cached_non_low_power_scheduler_boundary(),
            GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
                cycle_count: 9,
                source_bitmask: ppu_source_bitmask
            }
        );
    }

    #[test]
    fn eventful_boundary_cache_invalidates_with_eventful_sources() {
        let mut cache = GbaMachineRuntimeDeadlineCache::default();
        cache.set_eventful_boundary(Some((8, GbaMachineRuntimeDeadlineSource::Ppu.bitmask())));

        assert_eq!(
            cache.cached_eventful_boundary(),
            GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
                cycle_count: 8,
                source_bitmask: GbaMachineRuntimeDeadlineSource::Ppu.bitmask()
            }
        );

        cache.invalidate_source(GbaMachineRuntimeDeadlineSource::Audio);

        assert_eq!(cache.cached_eventful_boundary(), GbaMachineRuntimeDeadlineBoundaryCacheEntry::Uncached);
    }

    #[test]
    fn scheduler_boundary_cache_invalidates_with_scheduler_sources() {
        let mut cache = GbaMachineRuntimeDeadlineCache::default();
        cache.set_non_low_power_scheduler_boundary(Some((8, GbaMachineRuntimeDeadlineSource::IrqDelay.bitmask())));

        assert_eq!(
            cache.cached_non_low_power_scheduler_boundary(),
            GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
                cycle_count: 8,
                source_bitmask: GbaMachineRuntimeDeadlineSource::IrqDelay.bitmask()
            }
        );

        cache.invalidate_source(GbaMachineRuntimeDeadlineSource::AudioMmioReplay);

        assert_eq!(
            cache.cached_non_low_power_scheduler_boundary(),
            GbaMachineRuntimeDeadlineBoundaryCacheEntry::Uncached
        );
    }

    #[test]
    fn unchanged_deadline_refresh_preserves_derived_boundary_caches() {
        let mut cache = GbaMachineRuntimeDeadlineCache::default();
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Ppu, Some(8));
        cache.set_eventful_boundary(Some((8, GbaMachineRuntimeDeadlineSource::Ppu.bitmask())));
        cache.set_non_low_power_scheduler_boundary(Some((8, GbaMachineRuntimeDeadlineSource::Ppu.bitmask())));

        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Ppu, Some(8));

        assert_eq!(
            cache.cached_eventful_boundary(),
            GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
                cycle_count: 8,
                source_bitmask: GbaMachineRuntimeDeadlineSource::Ppu.bitmask()
            }
        );
        assert_eq!(
            cache.cached_non_low_power_scheduler_boundary(),
            GbaMachineRuntimeDeadlineBoundaryCacheEntry::Boundary {
                cycle_count: 8,
                source_bitmask: GbaMachineRuntimeDeadlineSource::Ppu.bitmask()
            }
        );
    }

    #[test]
    fn exact_boundary_consumption_keeps_unserviced_advanceable_deadlines() {
        let mut cache = GbaMachineRuntimeDeadlineCache::default();
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Ppu, Some(5));
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Audio, Some(7));
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Timer, Some(0));
        cache.set_cycle_count(GbaMachineRuntimeDeadlineSource::Serial, Some(1));
        cache.set_eventful_boundary(Some((0, GbaMachineRuntimeDeadlineSource::Timer.bitmask())));
        cache.set_non_low_power_scheduler_boundary(Some((0, GbaMachineRuntimeDeadlineSource::Timer.bitmask())));

        cache.consume_exact_boundary_cycle(GbaMachineRuntimeDeadlineSource::Timer.bitmask() | GbaMachineRuntimeDeadlineSource::Audio.bitmask());

        assert_eq!(cache.cycle_count(GbaMachineRuntimeDeadlineSource::Ppu), Some(4));
        assert!(!cache.is_valid(GbaMachineRuntimeDeadlineSource::Audio));
        assert!(!cache.is_valid(GbaMachineRuntimeDeadlineSource::Timer));
        assert!(!cache.is_valid(GbaMachineRuntimeDeadlineSource::Serial));
        assert_eq!(cache.cached_eventful_boundary(), GbaMachineRuntimeDeadlineBoundaryCacheEntry::Uncached);
        assert_eq!(
            cache.cached_non_low_power_scheduler_boundary(),
            GbaMachineRuntimeDeadlineBoundaryCacheEntry::Uncached
        );
    }
}
