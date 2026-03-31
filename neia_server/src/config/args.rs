use clap::Parser;
use serde::Deserialize;

#[derive(Debug, Default, Parser, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Args {
    /// Enable no_auth to connect to server without ConnectToken
    #[arg(long, action)]
    pub no_auth: bool,

    /// Enable no_state to start without checking if state is available
    #[arg(long, action)]
    pub no_state: bool,
}
