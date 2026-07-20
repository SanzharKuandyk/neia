pub mod client;
pub mod config;
pub mod error;
pub mod events;
mod poll;
mod transport;

pub use client::Client;
#[cfg(feature = "steam")]
pub use config::SteamConnectInfo;
pub use config::{
    ClientConfig, ConnectTarget, LocalConnectInfo, NetcodeConnectTarget, RemoteConnectInfo,
};
pub use error::{ClientError, ClientStatus};
pub use events::{ClientEvent, IncomingBatch};
