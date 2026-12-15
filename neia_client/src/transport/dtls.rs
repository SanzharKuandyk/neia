use std::time::Instant;

use neia_shared::{NetworkConfig, UserData, server::channel::connection_limits};
use sapsan::{DtlsClient, EndpointSettings, Fingerprint};

use crate::{config::DtlsConnectTarget, error::ClientError};

use super::{NeiaClientTransport, SapsanClient};

pub(crate) fn connect(
    network: &NetworkConfig,
    target: DtlsConnectTarget,
    user_data: &UserData,
    now: Instant,
) -> Result<SapsanClient, ClientError> {
    let (server_addr, fingerprint, credential) = match target {
        DtlsConnectTarget::Grant(grant) => (grant.server_addr, grant.fingerprint, grant.credential),
        DtlsConnectTarget::Direct {
            server_addr,
            fingerprint,
        } => {
            let credential = postcard::to_allocvec(user_data)
                .map_err(|err| ClientError::InvalidUserData(err.to_string()))?;
            (server_addr, fingerprint, credential)
        }
    };

    let transport = DtlsClient::connect(
        ("0.0.0.0", 0),
        server_addr,
        Fingerprint::from_sha256(fingerprint),
        EndpointSettings::DEFAULT.max_datagram_bytes,
        EndpointSettings::DEFAULT.packets_per_pass,
        now,
    )
    .map_err(|err| ClientError::Network(err.to_string()))?;

    SapsanClient::with_transport(
        NeiaClientTransport::Dtls(Box::new(transport)),
        &credential,
        connection_limits(network),
        now,
    )
    .map_err(|err| ClientError::Network(err.to_string()))
}
