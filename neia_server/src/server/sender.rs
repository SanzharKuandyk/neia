use neia_shared::server::{
    DeltaData, channel::ServerChannel, error::ServerError, message::MessageTarget,
    response::ServerResponse,
};

use crate::server::transport::GameServer;

pub async fn send_message(
    server: &mut GameServer,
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
                server.send(client_id, channel, serialized_message)?;
            }
        }
        MessageTarget::AllExceptOne(except_id) => {
            server.broadcast_except(except_id, channel, serialized_message);
        }
        MessageTarget::All => {
            server.broadcast(channel, serialized_message);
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
    server: &mut GameServer,
    client_id: u64,
    error: ServerError,
    tick: u64,
) -> Result<(), ServerError> {
    let error_message = ServerResponse::error(tick, error);

    let serialized = error_message
        .to_bytes()
        .map_err(|e| ServerError::EncodeError(Some(e.to_string().into())))?;

    server.send(client_id, ServerChannel::Errors, serialized)
}

/// Broadcast deltas to all clients on the requested channel.
/// Returns `Ok(true)` if deltas were sent, `Ok(false)` if no deltas, or `Err` if serialization failed.
pub fn broadcast_deltas(
    server: &mut GameServer,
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

    server.broadcast(channel, serialized);
    Ok(true)
}
