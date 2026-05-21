use common_errors::DolrusError;

use super::GbaLinkedSession;
use emulation_gba_machine::{
    GbaMachine, GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiBulkMemoryPlanImportSummary, GbaMachineArm7tdmiImportedStaticPreparedImage,
    GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedPayloadImportBatchGroup, GbaMachineArm7tdmiPreparedPayloadImportSummary,
    GbaMachineArm7tdmiPreparedPayloadImports, GbaMachineArm7tdmiPreparedRegisterEntryImport, GbaMachineArm7tdmiSharedRomBlockCache,
    GbaMachineArm7tdmiSharedRomDecodeCache, GbaMachineArm7tdmiStaticPreparedImageIdentity, GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShard,
    GbaMachineArm7tdmiStaticPreparedPayloadSource,
};
use rayon::prelude::*;
use std::sync::Arc;
use std::time::Instant;

const PARALLEL_STATIC_IMPORT_MIN_MACHINE_COUNT: usize = 2;
const PARALLEL_STATIC_PREPARED_PAYLOAD_BUILD_MIN_BATCH_COUNT: usize = 2;
const STATIC_PREPARED_PAYLOAD_IMPORT_GROUP_TARGET_SHARD_COUNT: usize = 2;

#[derive(Clone, Copy, Debug)]
struct GbaLinkedSessionStaticPreparedEntryImportBatch<'a> {
    register_entry_imports: &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
    block_memory_entry_imports: &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
}

#[derive(Debug, Default)]
struct GbaLinkedSessionStaticPreparedEntryImportBatchCollection<'a> {
    batches: Vec<GbaLinkedSessionStaticPreparedEntryImportBatch<'a>>,
    register_entry_import_count: usize,
    block_memory_entry_import_count: usize,
}

#[derive(Debug, Default)]
struct GbaLinkedSessionStaticPreparedPayloadImportBatchGroups {
    payload_import_batch_groups: Box<[GbaMachineArm7tdmiPreparedPayloadImportBatchGroup]>,
    payload_build_shard_count: usize,
    summary: GbaMachineArm7tdmiPreparedPayloadImportSummary,
}

#[derive(Debug, Default)]
struct GbaLinkedSessionStaticPreparedImageBuildOutput {
    prepared_image: Option<Arc<GbaMachineArm7tdmiImportedStaticPreparedImage>>,
    payload_build_shard_count: usize,
    payload_import_summary: GbaMachineArm7tdmiPreparedPayloadImportSummary,
    payload_build_elapsed_nanoseconds: u64,
    payload_image_build_elapsed_nanoseconds: u64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionStaticPreparedPayloadPublicationStats {
    prepared_entry_batch_count: usize,
    prepared_register_entry_import_count: usize,
    prepared_block_memory_entry_import_count: usize,
    payload_build_shard_count: usize,
    payload_import_batch_count: usize,
    payload_import_arm_payload_count: usize,
    payload_import_thumb_payload_count: usize,
    payload_import_first_instruction_address: Option<u32>,
    payload_import_last_instruction_address: Option<u32>,
    payload_import_first_page_index: Option<usize>,
    payload_import_last_page_index: Option<usize>,
    payload_build_elapsed_nanoseconds: u64,
    payload_image_build_elapsed_nanoseconds: u64,
    payload_image_install_elapsed_nanoseconds: u64,
    payload_import_elapsed_nanoseconds: u64,
}

impl<'a> GbaLinkedSessionStaticPreparedEntryImportBatch<'a> {
    fn non_empty(
        register_entry_imports: &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
        block_memory_entry_imports: &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    ) -> Option<Self> {
        if register_entry_imports.is_empty() && block_memory_entry_imports.is_empty() {
            None
        } else {
            Some(Self {
                register_entry_imports,
                block_memory_entry_imports,
            })
        }
    }

    const fn register_entry_import_count(self) -> usize {
        self.register_entry_imports.len()
    }

    const fn block_memory_entry_import_count(self) -> usize {
        self.block_memory_entry_imports.len()
    }
}

impl<'a> GbaLinkedSessionStaticPreparedEntryImportBatchCollection<'a> {
    fn from_entry_import_batches(
        entry_import_batches: impl IntoIterator<
            Item = (
                &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
                &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
            ),
        >
    ) -> Self {
        let mut collection = Self::default();
        for (register_entry_imports, block_memory_entry_imports) in entry_import_batches {
            let Some(batch) = GbaLinkedSessionStaticPreparedEntryImportBatch::non_empty(register_entry_imports, block_memory_entry_imports) else {
                continue;
            };
            collection.register_entry_import_count = collection
                .register_entry_import_count
                .saturating_add(batch.register_entry_import_count());
            collection.block_memory_entry_import_count = collection
                .block_memory_entry_import_count
                .saturating_add(batch.block_memory_entry_import_count());
            collection.batches.push(batch);
        }
        collection
    }
}

impl GbaLinkedSessionStaticPreparedPayloadPublicationStats {
    pub const fn prepared_entry_batch_count(self) -> usize {
        self.prepared_entry_batch_count
    }

    pub const fn prepared_register_entry_import_count(self) -> usize {
        self.prepared_register_entry_import_count
    }

    pub const fn prepared_block_memory_entry_import_count(self) -> usize {
        self.prepared_block_memory_entry_import_count
    }

    pub const fn payload_build_shard_count(self) -> usize {
        self.payload_build_shard_count
    }

    pub const fn payload_import_batch_count(self) -> usize {
        self.payload_import_batch_count
    }

    pub const fn payload_import_arm_payload_count(self) -> usize {
        self.payload_import_arm_payload_count
    }

    pub const fn payload_import_thumb_payload_count(self) -> usize {
        self.payload_import_thumb_payload_count
    }

    pub const fn payload_import_first_instruction_address(self) -> Option<u32> {
        self.payload_import_first_instruction_address
    }

    pub const fn payload_import_last_instruction_address(self) -> Option<u32> {
        self.payload_import_last_instruction_address
    }

    pub const fn payload_import_first_page_index(self) -> Option<usize> {
        self.payload_import_first_page_index
    }

    pub const fn payload_import_last_page_index(self) -> Option<usize> {
        self.payload_import_last_page_index
    }

    pub const fn payload_build_elapsed_nanoseconds(self) -> u64 {
        self.payload_build_elapsed_nanoseconds
    }

    pub const fn payload_image_build_elapsed_nanoseconds(self) -> u64 {
        self.payload_image_build_elapsed_nanoseconds
    }

    pub const fn payload_image_install_elapsed_nanoseconds(self) -> u64 {
        self.payload_image_install_elapsed_nanoseconds
    }

    pub const fn payload_import_elapsed_nanoseconds(self) -> u64 {
        self.payload_import_elapsed_nanoseconds
    }
}

impl GbaLinkedSession {
    pub fn configure_arm7tdmi_runtime_for_all_machines(
        &mut self,
        shared_rom_decode_cache: Arc<GbaMachineArm7tdmiSharedRomDecodeCache>,
        shared_rom_block_cache: Arc<GbaMachineArm7tdmiSharedRomBlockCache>,
        execution_diagnostics_enabled: bool,
        arm7tdmi_performance_counters_enabled: bool,
    ) -> Result<(), DolrusError> {
        if self.machines.len() >= PARALLEL_STATIC_IMPORT_MIN_MACHINE_COUNT {
            self.machines.par_iter_mut().for_each(|machine| {
                configure_arm7tdmi_runtime_for_machine(
                    machine,
                    &shared_rom_decode_cache,
                    &shared_rom_block_cache,
                    execution_diagnostics_enabled,
                    arm7tdmi_performance_counters_enabled,
                );
            });
        } else {
            for machine in &mut self.machines {
                configure_arm7tdmi_runtime_for_machine(
                    machine,
                    &shared_rom_decode_cache,
                    &shared_rom_block_cache,
                    execution_diagnostics_enabled,
                    arm7tdmi_performance_counters_enabled,
                );
            }
        }

        Ok(())
    }

    pub fn set_execution_diagnostics_enabled_for_all_machines(
        &mut self,
        enabled: bool,
    ) -> Result<(), DolrusError> {
        for machine in &mut self.machines {
            machine.set_execution_diagnostics_enabled(enabled);
        }

        Ok(())
    }

    pub fn set_arm7tdmi_performance_counters_enabled_for_all_machines(
        &mut self,
        enabled: bool,
    ) -> Result<(), DolrusError> {
        for machine in &mut self.machines {
            machine.set_arm7tdmi_performance_counters_enabled(enabled);
        }

        Ok(())
    }

    pub fn set_shared_arm7tdmi_rom_decode_cache_for_all_machines(
        &mut self,
        shared_rom_decode_cache: Arc<GbaMachineArm7tdmiSharedRomDecodeCache>,
    ) -> Result<(), DolrusError> {
        for machine in &mut self.machines {
            machine.set_shared_arm7tdmi_rom_decode_cache(Arc::clone(&shared_rom_decode_cache));
        }

        Ok(())
    }

    pub fn set_shared_arm7tdmi_rom_block_cache_for_all_machines(
        &mut self,
        shared_rom_block_cache: Arc<GbaMachineArm7tdmiSharedRomBlockCache>,
    ) -> Result<(), DolrusError> {
        for machine in &mut self.machines {
            machine.set_shared_arm7tdmi_rom_block_cache(Arc::clone(&shared_rom_block_cache));
        }

        Ok(())
    }

    pub fn import_static_arm7tdmi_bulk_memory_plans_for_all_machines(
        &mut self,
        plan_imports: &[GbaMachineArm7tdmiBulkMemoryPlanImport],
    ) -> Result<(), DolrusError> {
        self.import_static_arm7tdmi_bulk_memory_plan_batches_for_all_machines(std::iter::once(plan_imports))
    }

    pub fn import_static_arm7tdmi_bulk_memory_plan_batches_for_all_machines<'a>(
        &mut self,
        plan_import_batches: impl IntoIterator<Item = &'a [GbaMachineArm7tdmiBulkMemoryPlanImport]>,
    ) -> Result<(), DolrusError> {
        let (plan_import_batches, plan_import_summary) =
            GbaMachineArm7tdmiBulkMemoryPlanImportSummary::from_non_empty_plan_import_batches_with_summary(plan_import_batches);
        if plan_import_batches.is_empty() {
            return Ok(());
        }
        let allow_parallel_import = self.machines.len() >= PARALLEL_STATIC_IMPORT_MIN_MACHINE_COUNT;
        import_static_arm7tdmi_bulk_memory_plan_batch_slices_for_machines(
            &mut self.machines,
            &plan_import_batches,
            &plan_import_summary,
            allow_parallel_import,
        );

        Ok(())
    }

    pub fn publish_static_arm7tdmi_prepared_payloads_for_all_machines(
        &mut self,
        register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    ) -> Result<(), DolrusError> {
        self.publish_static_arm7tdmi_prepared_payload_batches_for_all_machines(std::iter::once((register_entry_imports, block_memory_entry_imports)))
    }

    pub fn publish_static_arm7tdmi_prepared_payload_batches_for_all_machines<'a>(
        &mut self,
        entry_import_batches: impl IntoIterator<
            Item = (
                &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
                &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
            ),
        >,
    ) -> Result<(), DolrusError> {
        self.publish_static_arm7tdmi_prepared_payload_batches_for_all_machines_with_stats(entry_import_batches)
            .map(|_| ())
    }

    pub fn publish_static_arm7tdmi_prepared_payload_and_bulk_memory_plan_batches_for_all_machines_with_stats<'a, 'b>(
        &mut self,
        plan_import_batches: impl IntoIterator<Item = &'b [GbaMachineArm7tdmiBulkMemoryPlanImport]>,
        entry_import_batches: impl IntoIterator<
            Item = (
                &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
                &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
            ),
        >,
    ) -> Result<GbaLinkedSessionStaticPreparedPayloadPublicationStats, DolrusError> {
        let (plan_import_batches, plan_import_summary) =
            GbaMachineArm7tdmiBulkMemoryPlanImportSummary::from_non_empty_plan_import_batches_with_summary(plan_import_batches);
        self.publish_static_arm7tdmi_prepared_payload_and_bulk_memory_plan_batch_slices_with_summary_for_all_machines_with_stats(
            &plan_import_batches,
            &plan_import_summary,
            entry_import_batches,
        )
    }

    pub fn publish_static_arm7tdmi_prepared_payload_and_bulk_memory_plan_batch_slices_with_summary_for_all_machines_with_stats<'a, B>(
        &mut self,
        plan_import_batches: &[B],
        plan_import_summary: &GbaMachineArm7tdmiBulkMemoryPlanImportSummary,
        entry_import_batches: impl IntoIterator<
            Item = (
                &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
                &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
            ),
        >,
    ) -> Result<GbaLinkedSessionStaticPreparedPayloadPublicationStats, DolrusError>
    where
        B: AsRef<[GbaMachineArm7tdmiBulkMemoryPlanImport]> + Sync,
    {
        let entry_import_batch_collection = GbaLinkedSessionStaticPreparedEntryImportBatchCollection::from_entry_import_batches(entry_import_batches);
        let mut stats = GbaLinkedSessionStaticPreparedPayloadPublicationStats {
            prepared_entry_batch_count: entry_import_batch_collection.batches.len(),
            prepared_register_entry_import_count: entry_import_batch_collection.register_entry_import_count,
            prepared_block_memory_entry_import_count: entry_import_batch_collection.block_memory_entry_import_count,
            ..GbaLinkedSessionStaticPreparedPayloadPublicationStats::default()
        };
        if self.machines.is_empty() {
            return Ok(stats);
        }
        let run_all_machine_imports_in_parallel = self.machines.len() >= PARALLEL_STATIC_IMPORT_MIN_MACHINE_COUNT;
        if entry_import_batch_collection.batches.is_empty() {
            import_static_arm7tdmi_bulk_memory_plan_batch_slices_for_machines(
                &mut self.machines,
                plan_import_batches,
                plan_import_summary,
                run_all_machine_imports_in_parallel,
            );
            return Ok(stats);
        }

        let Some((source_machine, target_machines)) = self.machines.split_first_mut() else {
            return Ok(stats);
        };

        source_machine.import_static_arm7tdmi_bulk_memory_plan_batch_slices_with_summary(plan_import_batches, plan_import_summary);
        let run_target_imports_in_parallel = target_machines.len().saturating_add(1) >= PARALLEL_STATIC_IMPORT_MIN_MACHINE_COUNT;
        let payload_import_started_at = Instant::now();
        let payload_source = source_machine.static_arm7tdmi_prepared_payload_source();
        let source_prepared_image_identity = source_machine.static_arm7tdmi_prepared_image_identity();
        let (image_build_output, ()) = rayon::join(
            || build_static_prepared_image_from_entry_batches(payload_source, &entry_import_batch_collection.batches, source_prepared_image_identity, true),
            || {
                import_static_arm7tdmi_bulk_memory_plan_batch_slices_for_machines(
                    target_machines,
                    plan_import_batches,
                    plan_import_summary,
                    run_target_imports_in_parallel,
                );
            },
        );

        stats.payload_build_elapsed_nanoseconds = image_build_output.payload_build_elapsed_nanoseconds;
        stats.payload_image_build_elapsed_nanoseconds = image_build_output.payload_image_build_elapsed_nanoseconds;
        stats.payload_build_shard_count = image_build_output.payload_build_shard_count;
        let payload_import_summary = image_build_output.payload_import_summary;
        stats.payload_import_batch_count = payload_import_summary.payload_import_batch_count();
        stats.payload_import_arm_payload_count = payload_import_summary.arm_payload_count();
        stats.payload_import_thumb_payload_count = payload_import_summary.thumb_payload_count();
        stats.payload_import_first_instruction_address = payload_import_summary.first_instruction_address();
        stats.payload_import_last_instruction_address = payload_import_summary.last_instruction_address();
        stats.payload_import_first_page_index = payload_import_summary.first_page_index();
        stats.payload_import_last_page_index = payload_import_summary.last_page_index();
        let Some(prepared_image) = image_build_output.prepared_image else {
            return Ok(stats);
        };

        let payload_image_install_started_at = Instant::now();
        let source_image_installed = source_machine.install_static_arm7tdmi_imported_prepared_image(Arc::clone(&prepared_image));
        debug_assert!(source_image_installed);
        if !target_machines.is_empty() {
            if run_target_imports_in_parallel {
                target_machines.par_iter_mut().for_each(|machine| {
                    install_static_prepared_image_or_build_machine_local_image(machine, &prepared_image, &entry_import_batch_collection.batches);
                });
            } else {
                for machine in target_machines {
                    install_static_prepared_image_or_build_machine_local_image(machine, &prepared_image, &entry_import_batch_collection.batches);
                }
            }
        }
        stats.payload_image_install_elapsed_nanoseconds = saturating_nanoseconds(payload_image_install_started_at);
        stats.payload_import_elapsed_nanoseconds = saturating_nanoseconds(payload_import_started_at);

        Ok(stats)
    }

    pub fn publish_static_arm7tdmi_prepared_payload_batches_for_all_machines_with_stats<'a>(
        &mut self,
        entry_import_batches: impl IntoIterator<
            Item = (
                &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
                &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
            ),
        >,
    ) -> Result<GbaLinkedSessionStaticPreparedPayloadPublicationStats, DolrusError> {
        let Some(source_machine) = self.machines.first() else {
            return Ok(GbaLinkedSessionStaticPreparedPayloadPublicationStats::default());
        };
        let entry_import_batch_collection = GbaLinkedSessionStaticPreparedEntryImportBatchCollection::from_entry_import_batches(entry_import_batches);
        let mut stats = GbaLinkedSessionStaticPreparedPayloadPublicationStats {
            prepared_entry_batch_count: entry_import_batch_collection.batches.len(),
            prepared_register_entry_import_count: entry_import_batch_collection.register_entry_import_count,
            prepared_block_memory_entry_import_count: entry_import_batch_collection.block_memory_entry_import_count,
            ..GbaLinkedSessionStaticPreparedPayloadPublicationStats::default()
        };
        if entry_import_batch_collection.batches.is_empty() {
            return Ok(stats);
        }
        let payload_build_started_at = Instant::now();
        let payload_import_batch_groups =
            static_prepared_payload_import_batch_groups_from_entry_batches(source_machine, &entry_import_batch_collection.batches, true);
        stats.payload_build_elapsed_nanoseconds = saturating_nanoseconds(payload_build_started_at);
        stats.payload_build_shard_count = payload_import_batch_groups.payload_build_shard_count;
        let payload_import_summary = payload_import_batch_groups.summary;
        stats.payload_import_batch_count = payload_import_summary.payload_import_batch_count();
        stats.payload_import_arm_payload_count = payload_import_summary.arm_payload_count();
        stats.payload_import_thumb_payload_count = payload_import_summary.thumb_payload_count();
        stats.payload_import_first_instruction_address = payload_import_summary.first_instruction_address();
        stats.payload_import_last_instruction_address = payload_import_summary.last_instruction_address();
        stats.payload_import_first_page_index = payload_import_summary.first_page_index();
        stats.payload_import_last_page_index = payload_import_summary.last_page_index();
        if stats.payload_import_batch_count == 0 {
            return Ok(stats);
        }
        let payload_import_started_at = Instant::now();
        let payload_image_build_started_at = Instant::now();
        let GbaLinkedSessionStaticPreparedPayloadImportBatchGroups {
            payload_import_batch_groups,
            summary,
            ..
        } = payload_import_batch_groups;
        let prepared_image = GbaMachine::build_static_arm7tdmi_imported_prepared_image_from_payload_batch_groups_with_identity(
            payload_import_batch_groups,
            summary,
            source_machine.static_arm7tdmi_prepared_image_identity(),
        );
        stats.payload_image_build_elapsed_nanoseconds = saturating_nanoseconds(payload_image_build_started_at);
        let Some((source_machine, target_machines)) = self.machines.split_first_mut() else {
            return Ok(stats);
        };
        let payload_image_install_started_at = Instant::now();
        let source_image_installed = source_machine.install_static_arm7tdmi_imported_prepared_image(Arc::clone(&prepared_image));
        debug_assert!(source_image_installed);
        if !target_machines.is_empty() {
            if target_machines.len().saturating_add(1) >= PARALLEL_STATIC_IMPORT_MIN_MACHINE_COUNT {
                target_machines.par_iter_mut().for_each(|machine| {
                    install_static_prepared_image_or_build_machine_local_image(machine, &prepared_image, &entry_import_batch_collection.batches);
                });
            } else {
                for machine in target_machines {
                    install_static_prepared_image_or_build_machine_local_image(machine, &prepared_image, &entry_import_batch_collection.batches);
                }
            }
        }
        stats.payload_image_install_elapsed_nanoseconds = saturating_nanoseconds(payload_image_install_started_at);
        stats.payload_import_elapsed_nanoseconds = saturating_nanoseconds(payload_import_started_at);

        Ok(stats)
    }
}

fn configure_arm7tdmi_runtime_for_machine(
    machine: &mut GbaMachine,
    shared_rom_decode_cache: &Arc<GbaMachineArm7tdmiSharedRomDecodeCache>,
    shared_rom_block_cache: &Arc<GbaMachineArm7tdmiSharedRomBlockCache>,
    execution_diagnostics_enabled: bool,
    arm7tdmi_performance_counters_enabled: bool,
) {
    machine.set_shared_arm7tdmi_rom_decode_cache(Arc::clone(shared_rom_decode_cache));
    machine.set_shared_arm7tdmi_rom_block_cache(Arc::clone(shared_rom_block_cache));
    machine.set_execution_diagnostics_enabled(execution_diagnostics_enabled);
    machine.set_arm7tdmi_performance_counters_enabled(arm7tdmi_performance_counters_enabled);
}

fn build_static_prepared_image_from_entry_batches(
    payload_source: GbaMachineArm7tdmiStaticPreparedPayloadSource<'_>,
    entry_import_batches: &[GbaLinkedSessionStaticPreparedEntryImportBatch<'_>],
    source_prepared_image_identity: Option<GbaMachineArm7tdmiStaticPreparedImageIdentity>,
    allow_parallel_build: bool,
) -> GbaLinkedSessionStaticPreparedImageBuildOutput {
    let payload_build_started_at = Instant::now();
    let payload_import_batch_groups =
        static_prepared_payload_import_batch_groups_from_payload_source(payload_source, entry_import_batches, allow_parallel_build);
    let payload_build_elapsed_nanoseconds = saturating_nanoseconds(payload_build_started_at);
    let payload_build_shard_count = payload_import_batch_groups.payload_build_shard_count;
    let payload_import_summary = payload_import_batch_groups.summary;
    if payload_import_summary.payload_import_batch_count() == 0 {
        return GbaLinkedSessionStaticPreparedImageBuildOutput {
            payload_build_shard_count,
            payload_import_summary,
            payload_build_elapsed_nanoseconds,
            ..GbaLinkedSessionStaticPreparedImageBuildOutput::default()
        };
    }

    let GbaLinkedSessionStaticPreparedPayloadImportBatchGroups {
        payload_import_batch_groups,
        summary,
        ..
    } = payload_import_batch_groups;
    let payload_image_build_started_at = Instant::now();
    let prepared_image = GbaMachine::build_static_arm7tdmi_imported_prepared_image_from_payload_batch_groups_with_identity(
        payload_import_batch_groups,
        summary,
        source_prepared_image_identity,
    );
    GbaLinkedSessionStaticPreparedImageBuildOutput {
        prepared_image: Some(prepared_image),
        payload_build_shard_count,
        payload_import_summary,
        payload_build_elapsed_nanoseconds,
        payload_image_build_elapsed_nanoseconds: saturating_nanoseconds(payload_image_build_started_at),
    }
}

fn import_static_arm7tdmi_bulk_memory_plan_batch_slices_for_machines<B>(
    machines: &mut [GbaMachine],
    plan_import_batches: &[B],
    plan_import_summary: &GbaMachineArm7tdmiBulkMemoryPlanImportSummary,
    allow_parallel_import: bool,
) where
    B: AsRef<[GbaMachineArm7tdmiBulkMemoryPlanImport]> + Sync,
{
    if machines.is_empty() || plan_import_batches.is_empty() || plan_import_summary.is_empty() {
        return;
    }

    if allow_parallel_import {
        machines.par_iter_mut().for_each(|machine| {
            machine.import_static_arm7tdmi_bulk_memory_plan_batch_slices_with_summary(plan_import_batches, plan_import_summary);
        });
    } else {
        for machine in machines {
            machine.import_static_arm7tdmi_bulk_memory_plan_batch_slices_with_summary(plan_import_batches, plan_import_summary);
        }
    }
}

fn saturating_nanoseconds(started_at: Instant) -> u64 {
    started_at.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64
}

fn install_static_prepared_image_or_build_machine_local_image(
    machine: &mut GbaMachine,
    prepared_image: &Arc<GbaMachineArm7tdmiImportedStaticPreparedImage>,
    entry_import_batches: &[GbaLinkedSessionStaticPreparedEntryImportBatch<'_>],
) {
    if machine.install_static_arm7tdmi_imported_prepared_image(Arc::clone(prepared_image)) {
        return;
    }

    let payload_import_batch_groups = static_prepared_payload_import_batch_groups_from_entry_batches(machine, entry_import_batches, false);
    let GbaLinkedSessionStaticPreparedPayloadImportBatchGroups {
        payload_import_batch_groups,
        summary,
        ..
    } = payload_import_batch_groups;
    let machine_local_image = GbaMachine::build_static_arm7tdmi_imported_prepared_image_from_payload_batch_groups_with_identity(
        payload_import_batch_groups,
        summary,
        machine.static_arm7tdmi_prepared_image_identity(),
    );
    let machine_local_image_installed = machine.install_static_arm7tdmi_imported_prepared_image(machine_local_image);
    debug_assert!(machine_local_image_installed);
}

fn static_prepared_payload_import_batch_groups_from_entry_batches(
    machine: &GbaMachine,
    entry_import_batches: &[GbaLinkedSessionStaticPreparedEntryImportBatch<'_>],
    allow_parallel_build: bool,
) -> GbaLinkedSessionStaticPreparedPayloadImportBatchGroups {
    static_prepared_payload_import_batch_groups_from_payload_source(
        machine.static_arm7tdmi_prepared_payload_source(),
        entry_import_batches,
        allow_parallel_build,
    )
}

fn static_prepared_payload_import_batch_groups_from_payload_source(
    payload_source: GbaMachineArm7tdmiStaticPreparedPayloadSource<'_>,
    entry_import_batches: &[GbaLinkedSessionStaticPreparedEntryImportBatch<'_>],
    allow_parallel_build: bool,
) -> GbaLinkedSessionStaticPreparedPayloadImportBatchGroups {
    if !allow_parallel_build {
        return static_prepared_payload_import_batch_groups_from_entry_batches_serial(payload_source, entry_import_batches);
    }

    let payload_entry_import_shards = static_prepared_payload_entry_import_shards_from_entry_batches(payload_source, entry_import_batches);
    if payload_entry_import_shards.len() >= PARALLEL_STATIC_PREPARED_PAYLOAD_BUILD_MIN_BATCH_COUNT {
        return static_prepared_payload_import_batch_groups_from_entry_import_shards_parallel(payload_source, &payload_entry_import_shards);
    }

    static_prepared_payload_import_batch_groups_from_entry_import_shards_serial(payload_source, &payload_entry_import_shards)
}

fn static_prepared_payload_import_batch_groups_from_entry_import_shards_parallel(
    payload_source: GbaMachineArm7tdmiStaticPreparedPayloadSource<'_>,
    payload_entry_import_shards: &[GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShard<'_>],
) -> GbaLinkedSessionStaticPreparedPayloadImportBatchGroups {
    let payload_build_shard_count = payload_entry_import_shards.len();
    let payload_import_batch_group_outputs: Vec<_> = payload_entry_import_shards
        .par_chunks(STATIC_PREPARED_PAYLOAD_IMPORT_GROUP_TARGET_SHARD_COUNT)
        .map(|payload_entry_import_shards| {
            static_prepared_payload_import_batch_group_from_entry_import_shard_chunk(payload_source, payload_entry_import_shards)
        })
        .collect();
    let mut payload_import_batch_groups = Vec::with_capacity(payload_import_batch_group_outputs.len());
    let mut summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::default();

    for payload_import_batch_group in payload_import_batch_group_outputs.into_iter().flatten() {
        summary.merge(payload_import_batch_group.summary());
        payload_import_batch_groups.push(payload_import_batch_group);
    }

    GbaLinkedSessionStaticPreparedPayloadImportBatchGroups {
        payload_import_batch_groups: payload_import_batch_groups.into_boxed_slice(),
        payload_build_shard_count,
        summary,
    }
}

fn static_prepared_payload_import_batch_group_from_entry_import_shard_chunk(
    payload_source: GbaMachineArm7tdmiStaticPreparedPayloadSource<'_>,
    payload_entry_import_shards: &[GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShard<'_>],
) -> Option<GbaMachineArm7tdmiPreparedPayloadImportBatchGroup> {
    let mut payload_import_batches = None;
    let mut summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::default();

    for payload_entry_import_shard in payload_entry_import_shards.iter().copied() {
        if let Some(payload_imports) = payload_source.build_non_empty_static_arm7tdmi_prepared_payload_import_shard(payload_entry_import_shard) {
            summary.merge(payload_imports.summary());
            payload_import_batches
                .get_or_insert_with(|| Vec::with_capacity(payload_entry_import_shards.len()))
                .push(payload_imports);
        }
    }

    payload_import_batches.map(|payload_import_batches| {
        GbaMachineArm7tdmiPreparedPayloadImportBatchGroup::new_with_summary(payload_import_batches, payload_entry_import_shards.len(), summary)
    })
}

fn static_prepared_payload_import_batch_groups_from_entry_import_shards_serial(
    payload_source: GbaMachineArm7tdmiStaticPreparedPayloadSource<'_>,
    payload_entry_import_shards: &[GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShard<'_>],
) -> GbaLinkedSessionStaticPreparedPayloadImportBatchGroups {
    let mut payload_import_batch_groups = Vec::new();
    let mut summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::default();
    let mut group_payload_build_shard_count = 0usize;
    let mut group_summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::default();
    let mut payload_import_batches = None;

    for payload_entry_import_shard in payload_entry_import_shards.iter().copied() {
        group_payload_build_shard_count = group_payload_build_shard_count.saturating_add(1);
        if let Some(payload_imports) = payload_source.build_non_empty_static_arm7tdmi_prepared_payload_import_shard(payload_entry_import_shard) {
            group_summary.merge(payload_imports.summary());
            payload_import_batches
                .get_or_insert_with(|| Vec::with_capacity(STATIC_PREPARED_PAYLOAD_IMPORT_GROUP_TARGET_SHARD_COUNT))
                .push(payload_imports);
        }

        if group_payload_build_shard_count == STATIC_PREPARED_PAYLOAD_IMPORT_GROUP_TARGET_SHARD_COUNT {
            push_static_prepared_payload_import_batch_group(
                &mut payload_import_batch_groups,
                &mut summary,
                payload_import_batches.take(),
                group_payload_build_shard_count,
                group_summary,
            );
            group_payload_build_shard_count = 0;
            group_summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::default();
        }
    }

    if group_payload_build_shard_count != 0 {
        push_static_prepared_payload_import_batch_group(
            &mut payload_import_batch_groups,
            &mut summary,
            payload_import_batches,
            group_payload_build_shard_count,
            group_summary,
        );
    }

    GbaLinkedSessionStaticPreparedPayloadImportBatchGroups {
        payload_import_batch_groups: payload_import_batch_groups.into_boxed_slice(),
        payload_build_shard_count: payload_entry_import_shards.len(),
        summary,
    }
}

fn static_prepared_payload_import_batch_groups_from_entry_batches_serial(
    payload_source: GbaMachineArm7tdmiStaticPreparedPayloadSource<'_>,
    entry_import_batches: &[GbaLinkedSessionStaticPreparedEntryImportBatch<'_>],
) -> GbaLinkedSessionStaticPreparedPayloadImportBatchGroups {
    let mut payload_import_batch_groups = Vec::new();
    let mut summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::default();
    let mut payload_build_shard_count = 0usize;
    let mut group_payload_build_shard_count = 0usize;
    let mut group_summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::default();
    let mut payload_import_batches = None;

    for entry_import_batch in entry_import_batches.iter().copied() {
        payload_source.for_each_static_prepared_payload_entry_import_shard(
            entry_import_batch.register_entry_imports,
            entry_import_batch.block_memory_entry_imports,
            |payload_entry_import_shard| {
                payload_build_shard_count = payload_build_shard_count.saturating_add(1);
                group_payload_build_shard_count = group_payload_build_shard_count.saturating_add(1);
                if let Some(payload_imports) = payload_source.build_non_empty_static_arm7tdmi_prepared_payload_import_shard(payload_entry_import_shard) {
                    group_summary.merge(payload_imports.summary());
                    payload_import_batches
                        .get_or_insert_with(|| Vec::with_capacity(STATIC_PREPARED_PAYLOAD_IMPORT_GROUP_TARGET_SHARD_COUNT))
                        .push(payload_imports);
                }

                if group_payload_build_shard_count == STATIC_PREPARED_PAYLOAD_IMPORT_GROUP_TARGET_SHARD_COUNT {
                    push_static_prepared_payload_import_batch_group(
                        &mut payload_import_batch_groups,
                        &mut summary,
                        payload_import_batches.take(),
                        group_payload_build_shard_count,
                        group_summary,
                    );
                    group_payload_build_shard_count = 0;
                    group_summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::default();
                }
            },
        );
    }

    if group_payload_build_shard_count != 0 {
        push_static_prepared_payload_import_batch_group(
            &mut payload_import_batch_groups,
            &mut summary,
            payload_import_batches,
            group_payload_build_shard_count,
            group_summary,
        );
    }

    GbaLinkedSessionStaticPreparedPayloadImportBatchGroups {
        payload_import_batch_groups: payload_import_batch_groups.into_boxed_slice(),
        payload_build_shard_count,
        summary,
    }
}

fn static_prepared_payload_entry_import_shards_from_entry_batches<'a>(
    payload_source: GbaMachineArm7tdmiStaticPreparedPayloadSource<'_>,
    entry_import_batches: &[GbaLinkedSessionStaticPreparedEntryImportBatch<'a>],
) -> Vec<GbaMachineArm7tdmiStaticPreparedPayloadEntryImportShard<'a>> {
    if entry_import_batches.len() >= PARALLEL_STATIC_PREPARED_PAYLOAD_BUILD_MIN_BATCH_COUNT {
        let payload_entry_import_shard_chunks: Vec<_> = entry_import_batches
            .par_chunks(STATIC_PREPARED_PAYLOAD_IMPORT_GROUP_TARGET_SHARD_COUNT)
            .map(|entry_import_batch_chunk| {
                let mut payload_entry_import_shards = Vec::new();
                for entry_import_batch in entry_import_batch_chunk.iter().copied() {
                    payload_source.for_each_static_prepared_payload_entry_import_shard(
                        entry_import_batch.register_entry_imports,
                        entry_import_batch.block_memory_entry_imports,
                        |payload_entry_import_shard| {
                            payload_entry_import_shards.push(payload_entry_import_shard);
                        },
                    );
                }
                payload_entry_import_shards
            })
            .collect();
        let payload_entry_import_shard_count = payload_entry_import_shard_chunks.iter().map(Vec::len).sum();
        let mut payload_entry_import_shards = Vec::with_capacity(payload_entry_import_shard_count);
        for mut payload_entry_import_shard_chunk in payload_entry_import_shard_chunks {
            payload_entry_import_shards.append(&mut payload_entry_import_shard_chunk);
        }
        return payload_entry_import_shards;
    }

    let mut payload_entry_import_shards = Vec::new();
    for entry_import_batch in entry_import_batches.iter().copied() {
        payload_source.for_each_static_prepared_payload_entry_import_shard(
            entry_import_batch.register_entry_imports,
            entry_import_batch.block_memory_entry_imports,
            |payload_entry_import_shard| {
                payload_entry_import_shards.push(payload_entry_import_shard);
            },
        );
    }

    payload_entry_import_shards
}

fn push_static_prepared_payload_import_batch_group(
    payload_import_batch_groups: &mut Vec<GbaMachineArm7tdmiPreparedPayloadImportBatchGroup>,
    summary: &mut GbaMachineArm7tdmiPreparedPayloadImportSummary,
    payload_import_batches: Option<Vec<GbaMachineArm7tdmiPreparedPayloadImports>>,
    payload_build_shard_count: usize,
    payload_import_summary: GbaMachineArm7tdmiPreparedPayloadImportSummary,
) {
    let Some(payload_import_batches) = payload_import_batches else {
        return;
    };
    let payload_import_batch_group =
        GbaMachineArm7tdmiPreparedPayloadImportBatchGroup::new_with_summary(payload_import_batches, payload_build_shard_count, payload_import_summary);
    summary.merge(payload_import_summary);
    payload_import_batch_groups.push(payload_import_batch_group);
}

#[cfg(test)]
mod tests {
    use super::*;
    use emulation_arm_core::ArmExecutionMode;
    use emulation_session_types::SessionId;

    #[test]
    fn prepared_payload_publication_stats_count_entry_batches_and_build_shards() {
        let mut linked_session = GbaLinkedSession::new(SessionId(1), 1).expect("linked session");
        let register_entry_imports = [
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 1),
        ];
        let block_memory_entry_imports = [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(
            0x0800_1002,
            ArmExecutionMode::Thumb,
            1,
        )];

        let stats = linked_session
            .publish_static_arm7tdmi_prepared_payload_batches_for_all_machines_with_stats(std::iter::once((
                register_entry_imports.as_slice(),
                block_memory_entry_imports.as_slice(),
            )))
            .expect("publication stats");

        assert_eq!(stats.prepared_entry_batch_count(), 1);
        assert_eq!(stats.prepared_register_entry_import_count(), 2);
        assert_eq!(stats.prepared_block_memory_entry_import_count(), 1);
        assert_eq!(stats.payload_build_shard_count(), 2);
        assert_eq!(stats.payload_import_batch_count(), 1);
        assert_eq!(stats.payload_import_arm_payload_count(), 0);
        assert!(stats.payload_import_thumb_payload_count() > 0);
        assert!(stats.payload_import_first_instruction_address().is_some());
        assert!(
            stats
                .payload_import_last_instruction_address()
                .expect("last payload import instruction address")
                >= stats
                    .payload_import_first_instruction_address()
                    .expect("first payload import instruction address")
        );
        assert!(stats.payload_import_first_page_index().is_some());
        assert!(stats.payload_import_last_page_index().is_some());
    }

    #[test]
    fn parallel_payload_build_queue_exposes_each_payload_shard() {
        let linked_session = GbaLinkedSession::new(SessionId(1), 1).expect("linked session");
        let register_entry_imports = [
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 1),
        ];
        let entry_import_batch_collection =
            GbaLinkedSessionStaticPreparedEntryImportBatchCollection::from_entry_import_batches(std::iter::once((register_entry_imports.as_slice(), &[][..])));
        let source_machine = linked_session.machines.first().expect("source machine");

        let payload_entry_import_shards = static_prepared_payload_entry_import_shards_from_entry_batches(
            source_machine.static_arm7tdmi_prepared_payload_source(),
            &entry_import_batch_collection.batches,
        );

        assert_eq!(payload_entry_import_shards.len(), 2);
    }

    #[test]
    fn parallel_payload_build_queue_preserves_entry_batch_order() {
        let linked_session = GbaLinkedSession::new(SessionId(1), 1).expect("linked session");
        let first_batch_register_entry_imports = [GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
            0x0800_1000,
            ArmExecutionMode::Thumb,
            1,
        )];
        let second_batch_register_entry_imports = [GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            1,
        )];
        let entry_import_batch_collection = GbaLinkedSessionStaticPreparedEntryImportBatchCollection::from_entry_import_batches([
            (first_batch_register_entry_imports.as_slice(), &[][..]),
            (second_batch_register_entry_imports.as_slice(), &[][..]),
        ]);
        let source_machine = linked_session.machines.first().expect("source machine");

        let payload_entry_import_shards = static_prepared_payload_entry_import_shards_from_entry_batches(
            source_machine.static_arm7tdmi_prepared_payload_source(),
            &entry_import_batch_collection.batches,
        );

        assert_eq!(payload_entry_import_shards.len(), 2);
        assert_eq!(payload_entry_import_shards[0].register_entry_imports()[0].instruction_address(), 0x0800_1000);
        assert_eq!(payload_entry_import_shards[1].register_entry_imports()[0].instruction_address(), 0x0800_0000);
    }

    #[test]
    fn parallel_payload_build_keeps_bounded_import_groups() {
        let linked_session = GbaLinkedSession::new(SessionId(1), 1).expect("linked session");
        let block_memory_entry_imports = [
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_2000, ArmExecutionMode::Thumb, 1),
        ];
        let entry_import_batch_collection = GbaLinkedSessionStaticPreparedEntryImportBatchCollection::from_entry_import_batches(std::iter::once((
            &[][..],
            block_memory_entry_imports.as_slice(),
        )));
        let source_machine = linked_session.machines.first().expect("source machine");

        let payload_import_batch_groups =
            static_prepared_payload_import_batch_groups_from_entry_batches(source_machine, &entry_import_batch_collection.batches, true);

        assert_eq!(payload_import_batch_groups.payload_build_shard_count, 3);
        assert_eq!(payload_import_batch_groups.payload_import_batch_groups.len(), 2);
        assert!(
            payload_import_batch_groups
                .payload_import_batch_groups
                .iter()
                .all(|payload_import_batch_group| payload_import_batch_group.payload_build_shard_count()
                    <= STATIC_PREPARED_PAYLOAD_IMPORT_GROUP_TARGET_SHARD_COUNT)
        );
    }

    #[test]
    fn parallel_payload_build_drops_empty_import_groups() {
        let linked_session = GbaLinkedSession::new(SessionId(1), 1).expect("linked session");
        let register_entry_imports = [
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_2000, ArmExecutionMode::Thumb, 1),
        ];
        let entry_import_batch_collection =
            GbaLinkedSessionStaticPreparedEntryImportBatchCollection::from_entry_import_batches(std::iter::once((register_entry_imports.as_slice(), &[][..])));
        let source_machine = linked_session.machines.first().expect("source machine");

        let payload_import_batch_groups =
            static_prepared_payload_import_batch_groups_from_entry_batches(source_machine, &entry_import_batch_collection.batches, true);

        assert_eq!(payload_import_batch_groups.payload_build_shard_count, 3);
        assert!(
            payload_import_batch_groups
                .payload_import_batch_groups
                .is_empty()
        );
        assert_eq!(payload_import_batch_groups.summary.payload_import_batch_count(), 0);
    }

    #[test]
    fn static_prepared_entry_import_batch_collection_counts_while_filtering_empty_batches() {
        let register_entry_imports = [
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 1),
        ];
        let block_memory_entry_imports = [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(
            0x0800_1002,
            ArmExecutionMode::Thumb,
            1,
        )];

        let collection = GbaLinkedSessionStaticPreparedEntryImportBatchCollection::from_entry_import_batches([
            (&[][..], &[][..]),
            (register_entry_imports.as_slice(), &[][..]),
            (&[][..], block_memory_entry_imports.as_slice()),
        ]);

        assert_eq!(collection.batches.len(), 2);
        assert_eq!(collection.register_entry_import_count, 2);
        assert_eq!(collection.block_memory_entry_import_count, 1);
    }
}
