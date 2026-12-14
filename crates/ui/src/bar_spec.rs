#[cfg(not(feature = "hot-reload"))]
mod static_impl {
    use aida_model::{AidaSensor, BarSpec, DisplayConfig, SystemSnapshot};

    pub fn build_spec(
        config: &DisplayConfig,
        snapshot: Option<&SystemSnapshot>,
        sensors: &[AidaSensor],
    ) -> BarSpec {
        aida_hot::build_spec(config, snapshot, sensors)
    }
}

#[cfg(not(feature = "hot-reload"))]
pub use static_impl::build_spec;

#[cfg(feature = "hot-reload")]
mod reloaded {
    use aida_hot as _;
    use aida_model::{AidaSensor, BarSpec, DisplayConfig, SystemSnapshot};

    #[hot_lib_reloader::hot_module(dylib = "aida_hot", lib_dir = env!("AIDA_HOT_LIB_DIR"))]
    mod hot {
        use aida_model::{AidaSensor, BarSpec, DisplayConfig, SystemSnapshot};

        hot_functions_from_file!("crates/hot/src/lib.rs");
    }

    pub fn build_spec(
        config: &DisplayConfig,
        snapshot: Option<&SystemSnapshot>,
        sensors: &[AidaSensor],
    ) -> BarSpec {
        hot::build_spec(config, snapshot, sensors)
    }
}

#[cfg(feature = "hot-reload")]
pub use reloaded::build_spec;
