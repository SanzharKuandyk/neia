use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportMode {
    #[default]
    Netcode,
    Steam,
}

impl fmt::Display for TransportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Netcode => f.write_str("netcode"),
            Self::Steam => f.write_str("steam"),
        }
    }
}

impl FromStr for TransportMode {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "netcode" => Ok(Self::Netcode),
            "steam" => Ok(Self::Steam),
            _ => Err("transport must be `netcode` or `steam`".to_string()),
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq, Serialize)]
pub struct ConnectionHello {
    pub team_id: Option<u8>,
    pub role_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{ConnectionHello, TransportMode};

    #[test]
    fn transport_mode_defaults_to_netcode() {
        assert_eq!(TransportMode::default(), TransportMode::Netcode);
        assert_eq!("steam".parse(), Ok(TransportMode::Steam));
    }

    #[test]
    fn connection_hello_round_trips() {
        let hello = ConnectionHello {
            team_id: Some(2),
            role_id: Some("healer".to_string()),
        };
        let bytes = postcard::to_allocvec(&hello).expect("hello should encode");
        let decoded: ConnectionHello = postcard::from_bytes(&bytes).expect("hello should decode");
        assert_eq!(decoded, hello);
    }
}
