use std::time::Instant;

use neia_shared::{
    ConnectionHello, ServerError, UserData,
    server::{
        channel::{NeiaChannels, ServerChannel},
        response::ServerResponse,
    },
};
use sapsan::{DisconnectReason, Event};

use crate::{
    error::ClientStatus,
    events::{ClientEvent, IncomingBatch},
    transport::SapsanClient,
};

pub(crate) fn update_connection(
    client: &mut SapsanClient,
    last_status: &mut ClientStatus,
    user_data: &UserData,
    hello_sent: &mut bool,
) -> Vec<ClientEvent> {
    let mut events = Vec::new();
    let now = Instant::now();

    if let Err(err) = client.poll(now) {
        events.push(ClientEvent::Error(ServerError::TransportError(Some(
            err.to_string().into(),
        ))));
    }

    while let Some(event) = client.next_event() {
        match event {
            Event::Connected(_) => {
                set_status(last_status, ClientStatus::Connected, &mut events);
            }
            Event::Disconnected(_, reason) => {
                let next = match reason {
                    DisconnectReason::Closed => ClientStatus::Disconnected,
                    other => ClientStatus::ConnectionError(format!("{other:?}")),
                };
                set_status(last_status, next, &mut events);
            }
        }
    }

    if client.id().is_some() && !*hello_sent {
        let hello = ConnectionHello {
            team_id: user_data.team_id,
            role_id: user_data.role_id.clone(),
        };
        match postcard::to_allocvec(&hello) {
            Ok(bytes) => match client.send(NeiaChannels::CONNECTION, bytes) {
                Ok(_) => *hello_sent = true,
                Err(err) => events.push(ClientEvent::Error(ServerError::TransportError(Some(
                    err.to_string().into(),
                )))),
            },
            Err(err) => events.push(ClientEvent::Error(ServerError::EncodeError(Some(
                err.to_string().into(),
            )))),
        }
    }

    if let Err(err) = client.flush(now) {
        events.push(ClientEvent::Error(ServerError::TransportError(Some(
            err.to_string().into(),
        ))));
    }

    events
}

fn set_status(last_status: &mut ClientStatus, next: ClientStatus, events: &mut Vec<ClientEvent>) {
    if next != *last_status {
        *last_status = next.clone();
        events.push(ClientEvent::StatusChanged(next));
    }
}

pub(crate) fn collect_channel_batches(
    client: &mut SapsanClient,
    channel: ServerChannel,
    events: &mut Vec<ClientEvent>,
    batches: &mut Vec<IncomingBatch>,
) {
    let channel_id: u8 = channel.into();
    while let Some(bytes) = client.receive(channel_id) {
        match ServerResponse::from_bytes(&bytes) {
            Ok(response) => push_response(channel, response, events, batches),
            Err(err) => {
                events.push(ClientEvent::Error(ServerError::DecodeError(Some(
                    err.to_string().into(),
                ))));
            }
        }
    }
}

fn push_response(
    channel: ServerChannel,
    response: ServerResponse,
    events: &mut Vec<ClientEvent>,
    batches: &mut Vec<IncomingBatch>,
) {
    let ServerResponse {
        tick,
        deltas,
        error,
    } = response;

    if let Some(error) = error {
        events.push(ClientEvent::Error(error));
    }

    if deltas.is_empty() {
        return;
    }

    batches.push(IncomingBatch {
        channel,
        tick,
        deltas,
    });
}
