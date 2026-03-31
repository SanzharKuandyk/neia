pub mod game_config;
pub mod loader;
pub mod paths;
pub mod validation;

// Re-export main loading functions
pub use game_config::load_game_config;
pub use loader::load_full_config;
pub use paths::{default_config_path, override_config_path};
pub use validation::{validate_config, validate_full_config};
