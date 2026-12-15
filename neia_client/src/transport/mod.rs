use std::{io, time::Instant};

use neia_shared::{NetworkConfig, UserData, server::channel::NeiaChannels};
use sapsan::{
    DefaultProfile,
    transport::{ClientTransport, ClientTransportEvent, TransportError},
};

use crate::{config::ConnectTarget, error::ClientError};

mod dtls;
#[cfg(feature = "steam")]
mod steam;

pub(crate) type SapsanClient = sapsan::Client<NeiaChannels, DefaultProfile, NeiaClientTransport>;

pub(crate) enum NeiaClientTransport {
    Dtls(Box<sapsan::DtlsClient>),
    #[cfg(feature = "steam")]
    Steam(Box<sapsan::SteamClient>),
}

impl NeiaClientTransport {
    pub(crate) fn connect(
        network: &NetworkConfig,
        target: ConnectTarget,
        user_data: &UserData,
        now: Instant,
    ) -> Result<SapsanClient, ClientError> {
        match target {
            ConnectTarget::Dtls(target) => dtls::connect(network, target, user_data, now),
            #[cfg(feature = "steam")]
            ConnectTarget::Steam(info) => steam::connect(network, info, now),
        }
    }
}

impl ClientTransport for NeiaClientTransport {
    fn poll(
        &mut self,
        now: Instant,
        on_event: &mut dyn FnMut(ClientTransportEvent<'_>),
    ) -> io::Result<()> {
        match self {
            Self::Dtls(inner) => inner.poll(now, on_event),
            #[cfg(feature = "steam")]
            Self::Steam(inner) => inner.poll(now, on_event),
        }
    }

    fn can_send(&self) -> bool {
        match self {
            Self::Dtls(inner) => inner.can_send(),
            #[cfg(feature = "steam")]
            Self::Steam(inner) => inner.can_send(),
        }
    }

    fn send(&mut self, plaintext: &[u8]) -> Result<(), TransportError> {
        match self {
            Self::Dtls(inner) => inner.send(plaintext),
            #[cfg(feature = "steam")]
            Self::Steam(inner) => inner.send(plaintext),
        }
    }

    fn flush(&mut self) -> io::Result<bool> {
        match self {
            Self::Dtls(inner) => inner.flush(),
            #[cfg(feature = "steam")]
            Self::Steam(inner) => inner.flush(),
        }
    }

    fn close(&mut self) {
        match self {
            Self::Dtls(inner) => inner.close(),
            #[cfg(feature = "steam")]
            Self::Steam(inner) => inner.close(),
        }
    }
}
