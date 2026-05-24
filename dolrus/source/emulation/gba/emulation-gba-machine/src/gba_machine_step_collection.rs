#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GbaMachineStepCollection {
    /// Execute one ARM7TDMI instruction at a time while collecting only live outputs.
    SingleInstruction,
    /// Collect only outputs required by live playback and host integration.
    RuntimeEssentials,
    /// Collect live outputs plus low-overhead samples for off-thread prepared refinement.
    RuntimeRefinement,
    /// Collect live outputs plus low-overhead ARM7TDMI performance counters.
    PerformanceCounters,
    /// Collect live outputs plus public diagnostic summaries.
    #[default]
    Full,
}

impl GbaMachineStepCollection {
    pub const fn live_playback() -> Self {
        Self::RuntimeEssentials
    }

    pub const fn single_instruction() -> Self {
        Self::SingleInstruction
    }

    pub const fn live_playback_with_refinement() -> Self {
        Self::RuntimeRefinement
    }

    pub const fn diagnostics() -> Self {
        Self::Full
    }

    pub const fn performance_counters() -> Self {
        Self::PerformanceCounters
    }

    pub const fn collect_public_timer_step_outcome(self) -> bool {
        matches!(self, Self::Full)
    }

    pub const fn collect_public_ppu_step_outcome(self) -> bool {
        matches!(self, Self::Full)
    }

    pub const fn collect_public_step_diagnostics(self) -> bool {
        matches!(self, Self::Full)
    }

    pub const fn collect_stepper_timing_diagnostics(self) -> bool {
        matches!(self, Self::PerformanceCounters | Self::Full)
    }

    pub const fn collect_effect_graph_refinement_samples(self) -> bool {
        matches!(self, Self::RuntimeRefinement | Self::PerformanceCounters | Self::Full)
    }

    pub const fn collect_step_outcome_effect_graph_refinement_samples(self) -> bool {
        self.collect_effect_graph_refinement_samples() && !self.collect_public_step_diagnostics()
    }

    pub const fn collect_arm7tdmi_performance_counters(self) -> bool {
        matches!(self, Self::PerformanceCounters | Self::Full)
    }

    pub const fn collect_dma_service_diagnostics(self) -> bool {
        matches!(self, Self::Full)
    }

    pub const fn collect_runtime_boundary_diagnostics(self) -> bool {
        matches!(self, Self::Full)
    }

    pub const fn prepared_execution_enabled(self) -> bool {
        !matches!(self, Self::SingleInstruction)
    }

    pub const fn active_block_execution_enabled(self) -> bool {
        !matches!(self, Self::SingleInstruction)
    }

    pub const fn runtime_prebatching_enabled(self) -> bool {
        !matches!(self, Self::SingleInstruction)
    }
}

#[cfg(test)]
mod tests {
    use super::GbaMachineStepCollection;

    #[test]
    fn live_playback_collection_avoids_public_diagnostics() {
        let collection = GbaMachineStepCollection::live_playback();

        assert_eq!(collection, GbaMachineStepCollection::RuntimeEssentials);
        assert!(!collection.collect_public_timer_step_outcome());
        assert!(!collection.collect_public_ppu_step_outcome());
        assert!(!collection.collect_public_step_diagnostics());
        assert!(!collection.collect_stepper_timing_diagnostics());
        assert!(!collection.collect_effect_graph_refinement_samples());
        assert!(!collection.collect_step_outcome_effect_graph_refinement_samples());
        assert!(!collection.collect_arm7tdmi_performance_counters());
        assert!(!collection.collect_dma_service_diagnostics());
        assert!(!collection.collect_runtime_boundary_diagnostics());
    }

    #[test]
    fn single_instruction_collection_disables_prepared_execution_lanes() {
        let collection = GbaMachineStepCollection::single_instruction();

        assert_eq!(collection, GbaMachineStepCollection::SingleInstruction);
        assert!(!collection.collect_public_timer_step_outcome());
        assert!(!collection.collect_public_ppu_step_outcome());
        assert!(!collection.collect_public_step_diagnostics());
        assert!(!collection.collect_stepper_timing_diagnostics());
        assert!(!collection.collect_effect_graph_refinement_samples());
        assert!(!collection.collect_step_outcome_effect_graph_refinement_samples());
        assert!(!collection.collect_arm7tdmi_performance_counters());
        assert!(!collection.collect_dma_service_diagnostics());
        assert!(!collection.collect_runtime_boundary_diagnostics());
        assert!(!collection.prepared_execution_enabled());
        assert!(!collection.active_block_execution_enabled());
        assert!(!collection.runtime_prebatching_enabled());
    }

    #[test]
    fn performance_counter_collection_keeps_live_step_shape() {
        let collection = GbaMachineStepCollection::performance_counters();

        assert_eq!(collection, GbaMachineStepCollection::PerformanceCounters);
        assert!(!collection.collect_public_timer_step_outcome());
        assert!(!collection.collect_public_ppu_step_outcome());
        assert!(!collection.collect_public_step_diagnostics());
        assert!(collection.collect_stepper_timing_diagnostics());
        assert!(collection.collect_effect_graph_refinement_samples());
        assert!(collection.collect_step_outcome_effect_graph_refinement_samples());
        assert!(collection.collect_arm7tdmi_performance_counters());
        assert!(!collection.collect_dma_service_diagnostics());
        assert!(!collection.collect_runtime_boundary_diagnostics());
    }

    #[test]
    fn live_refinement_collection_samples_without_public_diagnostics_or_counters() {
        let collection = GbaMachineStepCollection::live_playback_with_refinement();

        assert_eq!(collection, GbaMachineStepCollection::RuntimeRefinement);
        assert!(!collection.collect_public_timer_step_outcome());
        assert!(!collection.collect_public_ppu_step_outcome());
        assert!(!collection.collect_public_step_diagnostics());
        assert!(!collection.collect_stepper_timing_diagnostics());
        assert!(collection.collect_effect_graph_refinement_samples());
        assert!(collection.collect_step_outcome_effect_graph_refinement_samples());
        assert!(!collection.collect_arm7tdmi_performance_counters());
        assert!(!collection.collect_dma_service_diagnostics());
        assert!(!collection.collect_runtime_boundary_diagnostics());
    }

    #[test]
    fn diagnostic_collection_keeps_public_summaries() {
        let collection = GbaMachineStepCollection::diagnostics();

        assert_eq!(collection, GbaMachineStepCollection::Full);
        assert!(collection.collect_public_timer_step_outcome());
        assert!(collection.collect_public_ppu_step_outcome());
        assert!(collection.collect_public_step_diagnostics());
        assert!(collection.collect_stepper_timing_diagnostics());
        assert!(collection.collect_effect_graph_refinement_samples());
        assert!(!collection.collect_step_outcome_effect_graph_refinement_samples());
        assert!(collection.collect_arm7tdmi_performance_counters());
        assert!(collection.collect_dma_service_diagnostics());
        assert!(collection.collect_runtime_boundary_diagnostics());
    }
}
