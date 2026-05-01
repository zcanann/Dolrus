pub const GBA_MACHINE_ARM7TDMI_BLOCK_FALLBACK_REASON_COUNT: usize = 9;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineArm7tdmiBlockFallbackReason {
    DiagnosticsEnabled,
    RuntimeBudgetEmpty,
    ActiveCursorMismatch,
    ActiveCursorMissing,
    LowPowerOrIrq,
    DirectSafeMemoryPlanMissing,
    DirectSafeMemoryPlanUnsupported,
    RegisterOnlyRunUnavailable,
    RuntimeBoundaryDeadline,
}

impl GbaMachineArm7tdmiBlockFallbackReason {
    pub const ALL: [Self; GBA_MACHINE_ARM7TDMI_BLOCK_FALLBACK_REASON_COUNT] = [
        Self::DiagnosticsEnabled,
        Self::RuntimeBudgetEmpty,
        Self::ActiveCursorMismatch,
        Self::ActiveCursorMissing,
        Self::LowPowerOrIrq,
        Self::DirectSafeMemoryPlanMissing,
        Self::DirectSafeMemoryPlanUnsupported,
        Self::RegisterOnlyRunUnavailable,
        Self::RuntimeBoundaryDeadline,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::DiagnosticsEnabled => 0,
            Self::RuntimeBudgetEmpty => 1,
            Self::ActiveCursorMismatch => 2,
            Self::ActiveCursorMissing => 3,
            Self::LowPowerOrIrq => 4,
            Self::DirectSafeMemoryPlanMissing => 5,
            Self::DirectSafeMemoryPlanUnsupported => 6,
            Self::RegisterOnlyRunUnavailable => 7,
            Self::RuntimeBoundaryDeadline => 8,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::DiagnosticsEnabled => "diagnostics_enabled",
            Self::RuntimeBudgetEmpty => "runtime_budget_empty",
            Self::ActiveCursorMismatch => "active_cursor_mismatch",
            Self::ActiveCursorMissing => "active_cursor_missing",
            Self::LowPowerOrIrq => "low_power_or_irq",
            Self::DirectSafeMemoryPlanMissing => "direct_safe_memory_plan_missing",
            Self::DirectSafeMemoryPlanUnsupported => "direct_safe_memory_plan_unsupported",
            Self::RegisterOnlyRunUnavailable => "register_only_run_unavailable",
            Self::RuntimeBoundaryDeadline => "runtime_boundary_deadline",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiPerformanceCounters {
    enabled: bool,
    generic_cached_dispatch_instruction_count: u64,
    active_block_tail_generic_instruction_count: u64,
    runtime_safe_active_block_tail_generic_instruction_count: u64,
    register_only_cached_instruction_count: u64,
    register_only_cached_block_run_count: u64,
    register_only_cached_block_run_instruction_count: u64,
    direct_safe_memory_plan_instruction_count: u64,
    runtime_quiet_window_query_count: u64,
    proven_eventless_runtime_flush_count: u64,
    proven_exact_boundary_runtime_flush_count: u64,
    generic_runtime_flush_count: u64,
    exact_runtime_boundary_cycle_count: u64,
    scheduler_only_runtime_boundary_count: u64,
    decode_cache_lookup_count: u64,
    decode_cache_hit_count: u64,
    block_cache_lookup_count: u64,
    block_cache_hit_count: u64,
    active_block_tail_cursor_lookup_count: u64,
    active_block_tail_cursor_hit_count: u64,
    fallback_reason_counts: [u64; GBA_MACHINE_ARM7TDMI_BLOCK_FALLBACK_REASON_COUNT],
}

impl GbaMachineArm7tdmiPerformanceCounters {
    pub const fn enabled(self) -> bool {
        self.enabled
    }

    pub const fn generic_cached_dispatch_instruction_count(self) -> u64 {
        self.generic_cached_dispatch_instruction_count
    }

    pub const fn active_block_tail_generic_instruction_count(self) -> u64 {
        self.active_block_tail_generic_instruction_count
    }

    pub const fn runtime_safe_active_block_tail_generic_instruction_count(self) -> u64 {
        self.runtime_safe_active_block_tail_generic_instruction_count
    }

    pub const fn register_only_cached_instruction_count(self) -> u64 {
        self.register_only_cached_instruction_count
    }

    pub const fn register_only_cached_block_run_count(self) -> u64 {
        self.register_only_cached_block_run_count
    }

    pub const fn register_only_cached_block_run_instruction_count(self) -> u64 {
        self.register_only_cached_block_run_instruction_count
    }

    pub const fn direct_safe_memory_plan_instruction_count(self) -> u64 {
        self.direct_safe_memory_plan_instruction_count
    }

    pub const fn runtime_quiet_window_query_count(self) -> u64 {
        self.runtime_quiet_window_query_count
    }

    pub const fn proven_eventless_runtime_flush_count(self) -> u64 {
        self.proven_eventless_runtime_flush_count
    }

    pub const fn proven_exact_boundary_runtime_flush_count(self) -> u64 {
        self.proven_exact_boundary_runtime_flush_count
    }

    pub const fn generic_runtime_flush_count(self) -> u64 {
        self.generic_runtime_flush_count
    }

    pub const fn exact_runtime_boundary_cycle_count(self) -> u64 {
        self.exact_runtime_boundary_cycle_count
    }

    pub const fn scheduler_only_runtime_boundary_count(self) -> u64 {
        self.scheduler_only_runtime_boundary_count
    }

    pub const fn decode_cache_lookup_count(self) -> u64 {
        self.decode_cache_lookup_count
    }

    pub const fn decode_cache_hit_count(self) -> u64 {
        self.decode_cache_hit_count
    }

    pub const fn block_cache_lookup_count(self) -> u64 {
        self.block_cache_lookup_count
    }

    pub const fn block_cache_hit_count(self) -> u64 {
        self.block_cache_hit_count
    }

    pub const fn active_block_tail_cursor_lookup_count(self) -> u64 {
        self.active_block_tail_cursor_lookup_count
    }

    pub const fn active_block_tail_cursor_hit_count(self) -> u64 {
        self.active_block_tail_cursor_hit_count
    }

    pub const fn fallback_reason_counts(self) -> [u64; GBA_MACHINE_ARM7TDMI_BLOCK_FALLBACK_REASON_COUNT] {
        self.fallback_reason_counts
    }

    pub const fn fallback_reason_count(
        self,
        reason: GbaMachineArm7tdmiBlockFallbackReason,
    ) -> u64 {
        self.fallback_reason_counts[reason.index()]
    }

    pub(crate) fn set_enabled(
        &mut self,
        enabled: bool,
    ) {
        self.enabled = enabled;
    }

    pub(crate) fn reset_counts(&mut self) {
        let enabled = self.enabled;
        *self = Self { enabled, ..Self::default() };
    }

    #[inline]
    pub(crate) fn record_generic_cached_dispatch_instruction(&mut self) {
        if self.enabled {
            self.generic_cached_dispatch_instruction_count = self.generic_cached_dispatch_instruction_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_active_block_tail_generic_instruction(&mut self) {
        if self.enabled {
            self.active_block_tail_generic_instruction_count = self
                .active_block_tail_generic_instruction_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_safe_active_block_tail_generic_instruction(&mut self) {
        if self.enabled {
            self.runtime_safe_active_block_tail_generic_instruction_count = self
                .runtime_safe_active_block_tail_generic_instruction_count
                .saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_register_only_cached_instruction(&mut self) {
        if self.enabled {
            self.register_only_cached_instruction_count = self.register_only_cached_instruction_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_register_only_cached_block_run(
        &mut self,
        instruction_count: u32,
    ) {
        if self.enabled {
            self.register_only_cached_block_run_count = self.register_only_cached_block_run_count.saturating_add(1);
            self.register_only_cached_block_run_instruction_count = self
                .register_only_cached_block_run_instruction_count
                .saturating_add(u64::from(instruction_count));
        }
    }

    #[inline]
    pub(crate) fn record_direct_safe_memory_plan_instruction(&mut self) {
        if self.enabled {
            self.direct_safe_memory_plan_instruction_count = self.direct_safe_memory_plan_instruction_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_runtime_quiet_window_query(&mut self) {
        if self.enabled {
            self.runtime_quiet_window_query_count = self.runtime_quiet_window_query_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_proven_eventless_runtime_flush(&mut self) {
        if self.enabled {
            self.proven_eventless_runtime_flush_count = self.proven_eventless_runtime_flush_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_proven_exact_boundary_runtime_flush(&mut self) {
        if self.enabled {
            self.proven_exact_boundary_runtime_flush_count = self.proven_exact_boundary_runtime_flush_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_generic_runtime_flush(&mut self) {
        if self.enabled {
            self.generic_runtime_flush_count = self.generic_runtime_flush_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_exact_runtime_boundary_cycle(&mut self) {
        if self.enabled {
            self.exact_runtime_boundary_cycle_count = self.exact_runtime_boundary_cycle_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_scheduler_only_runtime_boundary(&mut self) {
        if self.enabled {
            self.scheduler_only_runtime_boundary_count = self.scheduler_only_runtime_boundary_count.saturating_add(1);
        }
    }

    #[inline]
    pub(crate) fn record_decode_cache_lookup(
        &mut self,
        hit: bool,
    ) {
        if self.enabled {
            self.decode_cache_lookup_count = self.decode_cache_lookup_count.saturating_add(1);
            if hit {
                self.decode_cache_hit_count = self.decode_cache_hit_count.saturating_add(1);
            }
        }
    }

    #[inline]
    pub(crate) fn record_block_cache_lookup(
        &mut self,
        hit: bool,
    ) {
        if self.enabled {
            self.block_cache_lookup_count = self.block_cache_lookup_count.saturating_add(1);
            if hit {
                self.block_cache_hit_count = self.block_cache_hit_count.saturating_add(1);
            }
        }
    }

    #[inline]
    pub(crate) fn record_active_block_tail_cursor_lookup(
        &mut self,
        hit: bool,
    ) {
        if self.enabled {
            self.active_block_tail_cursor_lookup_count = self.active_block_tail_cursor_lookup_count.saturating_add(1);
            if hit {
                self.active_block_tail_cursor_hit_count = self.active_block_tail_cursor_hit_count.saturating_add(1);
            }
        }
    }

    #[inline]
    pub(crate) fn record_fallback_reason(
        &mut self,
        reason: GbaMachineArm7tdmiBlockFallbackReason,
    ) {
        if self.enabled {
            let reason_index = reason.index();
            self.fallback_reason_counts[reason_index] = self.fallback_reason_counts[reason_index].saturating_add(1);
        }
    }
}
