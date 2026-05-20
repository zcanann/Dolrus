use crate::{RuntimeGbaEffectGraphStartupAnalysis, build_runtime_gba_effect_graph_startup_analysis};
use common_errors::DolrusError;
use emulation_gba_cartridge::GbaCartridgeRomLoadPlan;
use emulation_gba_machine::GbaMachineArm7tdmiStaticPreparedImageIdentity;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock, RwLock},
    time::SystemTime,
};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct RuntimeGbaRomLoadPlanCacheKey {
    canonical_rom_path: PathBuf,
    byte_count: u64,
    modified_time: Option<SystemTime>,
}

#[derive(Debug)]
pub(crate) struct RuntimeGbaCachedRomLoadPlan {
    cache_key: RuntimeGbaRomLoadPlanCacheKey,
    rom_load_plan: Arc<GbaCartridgeRomLoadPlan>,
    static_prepared_image_identity: GbaMachineArm7tdmiStaticPreparedImageIdentity,
}

static ROM_LOAD_PLAN_CACHE: OnceLock<RwLock<HashMap<RuntimeGbaRomLoadPlanCacheKey, Arc<RuntimeGbaCachedRomLoadPlan>>>> = OnceLock::new();
static ROM_STARTUP_EFFECT_GRAPH_ANALYSIS_CACHE: OnceLock<RwLock<HashMap<RuntimeGbaRomLoadPlanCacheKey, Arc<RuntimeGbaEffectGraphStartupAnalysis>>>> =
    OnceLock::new();

pub(crate) fn load_cached_rom_load_plan_from_path(rom_path: &Path) -> Result<Arc<RuntimeGbaCachedRomLoadPlan>, DolrusError> {
    let cache_key = RuntimeGbaRomLoadPlanCacheKey::from_path(rom_path)?;
    let cache = ROM_LOAD_PLAN_CACHE.get_or_init(|| RwLock::new(HashMap::new()));

    if let Some(cached_load_plan) = cache
        .read()
        .map_err(|_| DolrusError::new("runtime GBA ROM load-plan cache read lock was poisoned"))?
        .get(&cache_key)
    {
        return Ok(Arc::clone(cached_load_plan));
    }

    let rom_bytes = std::fs::read(rom_path).map_err(|error| DolrusError::new(format!("Failed to read ROM bytes from {}: {}", rom_path.display(), error)))?;
    let built_rom_load_plan = Arc::new(GbaCartridgeRomLoadPlan::from_rom_byte_vec(rom_bytes)?);
    let built_load_plan = Arc::new(RuntimeGbaCachedRomLoadPlan::new(cache_key.clone(), built_rom_load_plan));
    let mut cache_guard = cache
        .write()
        .map_err(|_| DolrusError::new("runtime GBA ROM load-plan cache write lock was poisoned"))?;
    Ok(Arc::clone(
        cache_guard
            .entry(cache_key)
            .or_insert_with(|| Arc::clone(&built_load_plan)),
    ))
}

pub(crate) fn load_cached_rom_startup_effect_graph_analysis_for_load_plan(
    rom_load_plan: &RuntimeGbaCachedRomLoadPlan
) -> Result<Arc<RuntimeGbaEffectGraphStartupAnalysis>, DolrusError> {
    let cache_key = rom_load_plan.cache_key();
    let cache = ROM_STARTUP_EFFECT_GRAPH_ANALYSIS_CACHE.get_or_init(|| RwLock::new(HashMap::new()));

    if let Some(cached_startup_analysis) = cache
        .read()
        .map_err(|_| DolrusError::new("runtime GBA ROM startup effect-graph analysis cache read lock was poisoned"))?
        .get(cache_key)
    {
        return Ok(Arc::clone(cached_startup_analysis));
    }

    let built_startup_analysis = Arc::new(build_runtime_gba_effect_graph_startup_analysis(rom_load_plan.visible_rom_bytes(), None));
    let mut cache_guard = cache
        .write()
        .map_err(|_| DolrusError::new("runtime GBA ROM startup effect-graph analysis cache write lock was poisoned"))?;
    Ok(Arc::clone(
        cache_guard
            .entry(cache_key.clone())
            .or_insert_with(|| Arc::clone(&built_startup_analysis)),
    ))
}

impl RuntimeGbaCachedRomLoadPlan {
    fn new(
        cache_key: RuntimeGbaRomLoadPlanCacheKey,
        rom_load_plan: Arc<GbaCartridgeRomLoadPlan>,
    ) -> Self {
        Self {
            cache_key,
            static_prepared_image_identity: GbaMachineArm7tdmiStaticPreparedImageIdentity::from_visible_rom_bytes(rom_load_plan.visible_rom_bytes()),
            rom_load_plan,
        }
    }

    fn cache_key(&self) -> &RuntimeGbaRomLoadPlanCacheKey {
        &self.cache_key
    }

    pub(crate) fn rom_load_plan(&self) -> &GbaCartridgeRomLoadPlan {
        &self.rom_load_plan
    }

    pub(crate) fn visible_rom_bytes(&self) -> &[u8] {
        self.rom_load_plan.visible_rom_bytes()
    }

    pub(crate) const fn static_prepared_image_identity(&self) -> GbaMachineArm7tdmiStaticPreparedImageIdentity {
        self.static_prepared_image_identity
    }
}

impl RuntimeGbaRomLoadPlanCacheKey {
    fn from_path(rom_path: &Path) -> Result<Self, DolrusError> {
        let metadata =
            std::fs::metadata(rom_path).map_err(|error| DolrusError::new(format!("Failed to inspect ROM metadata from {}: {}", rom_path.display(), error)))?;
        let canonical_rom_path =
            std::fs::canonicalize(rom_path).map_err(|error| DolrusError::new(format!("Failed to canonicalize ROM path {}: {}", rom_path.display(), error)))?;
        let modified_time = metadata.modified().ok();

        Ok(Self {
            canonical_rom_path,
            byte_count: metadata.len(),
            modified_time,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{load_cached_rom_load_plan_from_path, load_cached_rom_startup_effect_graph_analysis_for_load_plan};
    use emulation_gba_machine::GbaMachineArm7tdmiStaticPreparedImageIdentity;
    use std::{
        fs,
        path::PathBuf,
        sync::Arc,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn returns_the_same_cached_load_plan_for_an_unchanged_rom_path() {
        let rom_path = temporary_rom_path("same-cached-plan");
        fs::write(&rom_path, test_rom_bytes(0x0000_0200)).expect("write test ROM");

        let first_load_plan = load_cached_rom_load_plan_from_path(&rom_path).expect("first load plan");
        let second_load_plan = load_cached_rom_load_plan_from_path(&rom_path).expect("second load plan");

        assert!(Arc::ptr_eq(&first_load_plan, &second_load_plan));

        fs::remove_file(rom_path).expect("remove test ROM");
    }

    #[test]
    fn rebuilds_the_cached_load_plan_when_rom_metadata_changes() {
        let rom_path = temporary_rom_path("changed-metadata");
        fs::write(&rom_path, test_rom_bytes(0x0000_0200)).expect("write first test ROM");

        let first_load_plan = load_cached_rom_load_plan_from_path(&rom_path).expect("first load plan");
        fs::write(&rom_path, test_rom_bytes(0x0000_0300)).expect("write second test ROM");
        let second_load_plan = load_cached_rom_load_plan_from_path(&rom_path).expect("second load plan");

        assert!(!Arc::ptr_eq(&first_load_plan, &second_load_plan));
        assert_eq!(second_load_plan.rom_load_plan().pristine_rom_byte_count(), 0x0000_0300);

        fs::remove_file(rom_path).expect("remove test ROM");
    }

    #[test]
    fn cached_load_plan_carries_static_prepared_image_identity() {
        let rom_path = temporary_rom_path("carried-static-image-identity");
        fs::write(&rom_path, test_rom_bytes(0x0000_0200)).expect("write test ROM");

        let load_plan = load_cached_rom_load_plan_from_path(&rom_path).expect("load plan");

        assert_eq!(
            load_plan.static_prepared_image_identity(),
            GbaMachineArm7tdmiStaticPreparedImageIdentity::from_visible_rom_bytes(load_plan.visible_rom_bytes())
        );

        fs::remove_file(rom_path).expect("remove test ROM");
    }

    #[test]
    fn returns_the_same_cached_startup_analysis_for_an_unchanged_rom_path() {
        let rom_path = temporary_rom_path("same-cached-startup-analysis");
        fs::write(&rom_path, test_rom_bytes(0x0000_0200)).expect("write test ROM");

        let load_plan = load_cached_rom_load_plan_from_path(&rom_path).expect("load plan");
        let first_startup_analysis = load_cached_rom_startup_effect_graph_analysis_for_load_plan(&load_plan).expect("first startup analysis");
        let second_startup_analysis = load_cached_rom_startup_effect_graph_analysis_for_load_plan(&load_plan).expect("second startup analysis");

        assert!(Arc::ptr_eq(&first_startup_analysis, &second_startup_analysis));

        fs::remove_file(rom_path).expect("remove test ROM");
    }

    fn temporary_rom_path(name: &str) -> PathBuf {
        let timestamp_nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("dolrus-runtime-gba-rom-cache-{name}-{}-{timestamp_nanos}.gba", std::process::id()))
    }

    fn test_rom_bytes(byte_count: usize) -> Vec<u8> {
        let mut rom_bytes = vec![0u8; byte_count];
        rom_bytes[0x00B2] = 0x96;
        rom_bytes
    }
}
