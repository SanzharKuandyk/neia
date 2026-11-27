use neia_shared::server::DeltaData;
use neia_shared::server::channel::ServerChannel;
use neia_shared::server::error::ServerError;
use neia_shared::server::message::MessageTarget;
use neia_shared::server::response::ServerResponse;
use renet2::{Bytes, ClientId, RenetServer};

pub(super) fn check_send_capacity(
    server: &RenetServer,
    client_id: ClientId,
    channel: ServerChannel,
    size: usize,
) -> Result<(), ServerError> {
    if !server.is_connected(client_id) {
        return Err(ServerError::RenetError(Some(
            format!("Client {client_id} disconnected").into(),
        )));
    }
    if !server.can_send_message(client_id, channel, size) {
        return Err(ServerError::RenetError(Some(
            format!("Insufficient send capacity for client {client_id} on {channel:?}").into(),
        )));
    }
    Ok(())
}

fn send_bytes(
    server: &mut RenetServer,
    client_id: ClientId,
    channel: ServerChannel,
    bytes: Bytes,
) -> Result<(), ServerError> {
    check_send_capacity(server, client_id, channel, bytes.len())?;
    server.send_message(client_id, channel, bytes);
    Ok(())
}

pub async fn send_message(
    server: &mut RenetServer,
    target: MessageTarget,
    message: ServerResponse,
    channel: ServerChannel,
    test_cid: Option<u64>,
) -> Result<(), ServerError> {
    tracing::debug!("Message: {:?}", message);
    let serialized_message = message.to_bytes().map_err(|e| {
        tracing::error!("Error serializing the message: {}", e);
        ServerError::EncodeError(Some("Error serializing the message".into()))
    })?;

    match target {
        MessageTarget::Single(client_id) => {
            if test_cid.is_none_or(|cid| cid == client_id) {
                send_bytes(server, client_id, channel, serialized_message.into())?;
            }
        }
        MessageTarget::AllExceptOne(except_id) => {
            server.broadcast_message_except(except_id, channel, serialized_message);
        }
        MessageTarget::All => {
            server.broadcast_message(channel, serialized_message);
        }
        MessageTarget::Team(_) => {
            return Err(neia_shared::invalid_state!(
                "Team delivery requires the game handler context"
            ));
        }
    }

    Ok(())
}

pub async fn send_err_message(
    server: &mut RenetServer,
    client_id: ClientId,
    error: ServerError,
    tick: u64,
) -> Result<(), ServerError> {
    let error_message = ServerResponse::error(tick, error);

    let serialized = error_message
        .to_bytes()
        .map_err(|e| ServerError::EncodeError(Some(e.to_string().into())))?;

    send_bytes(server, client_id, ServerChannel::Errors, serialized.into())
}

/// Broadcast deltas to all clients on reliable ordered channel
/// Returns Ok(true) if deltas were sent, Ok(false) if no deltas, Err if serialization failed
pub fn broadcast_deltas(
    server: &mut RenetServer,
    tick: u64,
    deltas: Vec<DeltaData>,
    channel: ServerChannel,
) -> Result<bool, ServerError> {
    if deltas.is_empty() {
        return Ok(false);
    }

    let response = ServerResponse {
        tick,
        deltas,
        error: None,
    };

    let serialized = response
        .to_bytes()
        .map_err(|e| ServerError::EncodeError(Some(e.to_string().into())))?;

    server.broadcast_message(channel, serialized);
    Ok(true)
}
