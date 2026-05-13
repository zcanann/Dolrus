#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectGraphPipelinePartitioning {
    target_items_per_partition: usize,
    parallel_min_partitions: usize,
}

impl EffectGraphPipelinePartitioning {
    pub const DEFAULT_TARGET_ITEMS_PER_PARTITION: usize = 1024;
    pub const DEFAULT_PARALLEL_MIN_PARTITIONS: usize = 2;

    pub const fn new(
        target_items_per_partition: usize,
        parallel_min_partitions: usize,
    ) -> Self {
        Self {
            target_items_per_partition: clamp_partition_floor(target_items_per_partition),
            parallel_min_partitions: clamp_partition_floor(parallel_min_partitions),
        }
    }

    pub const fn serial() -> Self {
        Self {
            target_items_per_partition: usize::MAX,
            parallel_min_partitions: usize::MAX,
        }
    }

    pub const fn target_items_per_partition(self) -> usize {
        self.target_items_per_partition
    }

    pub const fn parallel_min_partitions(self) -> usize {
        self.parallel_min_partitions
    }

    pub fn partition_count(
        self,
        item_count: usize,
    ) -> usize {
        item_count.saturating_add(self.target_items_per_partition.saturating_sub(1)) / self.target_items_per_partition
    }

    pub fn should_run_parallel(
        self,
        item_count: usize,
    ) -> bool {
        self.partition_count(item_count) >= self.parallel_min_partitions
    }
}

impl Default for EffectGraphPipelinePartitioning {
    fn default() -> Self {
        Self::new(Self::DEFAULT_TARGET_ITEMS_PER_PARTITION, Self::DEFAULT_PARALLEL_MIN_PARTITIONS)
    }
}

const fn clamp_partition_floor(value: usize) -> usize {
    if value == 0 { 1 } else { value }
}

#[cfg(test)]
mod tests {
    use super::EffectGraphPipelinePartitioning;

    #[test]
    fn partitioning_clamps_zero_inputs_to_one() {
        let partitioning = EffectGraphPipelinePartitioning::new(0, 0);

        assert_eq!(partitioning.target_items_per_partition(), 1);
        assert_eq!(partitioning.parallel_min_partitions(), 1);
    }

    #[test]
    fn partition_count_rounds_up_without_allocating_ranges() {
        let partitioning = EffectGraphPipelinePartitioning::new(4, 2);

        assert_eq!(partitioning.partition_count(0), 0);
        assert_eq!(partitioning.partition_count(1), 1);
        assert_eq!(partitioning.partition_count(4), 1);
        assert_eq!(partitioning.partition_count(5), 2);
    }

    #[test]
    fn parallel_threshold_uses_partition_count() {
        let partitioning = EffectGraphPipelinePartitioning::new(4, 2);

        assert!(!partitioning.should_run_parallel(4));
        assert!(partitioning.should_run_parallel(5));
    }
}
