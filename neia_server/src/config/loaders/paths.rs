use std::path::PathBuf;

pub fn default_config_path() -> PathBuf {
    PathBuf::from("config/default_config.yaml")
}

pub fn override_config_path() -> PathBuf {
    PathBuf::from("config/override_config.json")
}
