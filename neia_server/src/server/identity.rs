use std::fmt;
use std::time::{Duration, Instant};

use hashbrown::HashMap;
use neia_shared::{ResumeToken, UserData};
use uuid::Uuid;

use crate::server::transport::TransportIdentity;

enum CredentialState {
    Issued(Instant),
    Connected,
    Disconnected(Instant),
}

struct Credential {
    user: UserData,
    state: CredentialState,
}

#[derive(Default)]
pub(crate) struct ResumeTokens {
    entries: HashMap<ResumeToken, Credential>,
}

impl fmt::Debug for ResumeTokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResumeTokens")
            .field("count", &self.entries.len())
            .finish()
    }
}

impl ResumeTokens {
    pub fn expire(&mut self, now: Instant, token_lifetime: Duration, resume_window: Duration) {
        self.entries.retain(|_, entry| match entry.state {
            CredentialState::Issued(at) => now.duration_since(at) < token_lifetime,
            CredentialState::Connected => true,
            CredentialState::Disconnected(at) => now.duration_since(at) < resume_window,
        });
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn user(&self, token: ResumeToken) -> Option<&UserData> {
        self.entries.get(&token).map(|entry| &entry.user)
    }

    pub fn issue(&mut self, user: UserData, now: Instant) -> ResumeToken {
        let token = ResumeToken(Uuid::new_v4());
        self.entries.insert(
            token,
            Credential {
                user,
                state: CredentialState::Issued(now),
            },
        );
        token
    }

    pub fn refresh(&mut self, token: ResumeToken, now: Instant) {
        if let Some(entry) = self.entries.get_mut(&token)
            && !matches!(entry.state, CredentialState::Connected)
        {
            entry.state = CredentialState::Issued(now);
        }
    }

    pub fn connected(&mut self, player: Uuid) {
        self.set_state(player, CredentialState::Connected);
    }

    pub fn disconnected(&mut self, player: Uuid, now: Instant) {
        self.set_state(player, CredentialState::Disconnected(now));
    }

    fn set_state(&mut self, player: Uuid, state: CredentialState) {
        if let Some(entry) = self
            .entries
            .values_mut()
            .find(|entry| entry.user.id == player)
        {
            entry.state = state;
        }
    }
}

struct JoinTicketEntry {
    identity: TransportIdentity,
    expires_at: Instant,
}

/// Short-lived, one-time bearer tickets handed out by `/token` and verified
/// synchronously during Sapsan DTLS admission.
#[derive(Default)]
pub(crate) struct JoinTickets {
    entries: HashMap<[u8; 16], JoinTicketEntry>,
}

impl fmt::Debug for JoinTickets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JoinTickets")
            .field("count", &self.entries.len())
            .finish()
    }
}

impl JoinTickets {
    pub fn issue(
        &mut self,
        identity: TransportIdentity,
        now: Instant,
        lifetime: Duration,
    ) -> [u8; 16] {
        self.entries.retain(|_, entry| now < entry.expires_at);
        let secret = *Uuid::new_v4().as_bytes();
        let expires_at = now.checked_add(lifetime).unwrap_or(now);
        self.entries.insert(
            secret,
            JoinTicketEntry {
                identity,
                expires_at,
            },
        );
        secret
    }

    pub fn consume(&mut self, credential: &[u8], now: Instant) -> Option<TransportIdentity> {
        self.entries.retain(|_, entry| now < entry.expires_at);
        let secret: [u8; 16] = credential.try_into().ok()?;
        let entry = self.entries.remove(&secret)?;
        (now < entry.expires_at).then_some(entry.identity)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_window_starts_at_disconnect() {
        let mut tokens = ResumeTokens::default();
        let id = Uuid::new_v4();
        let start = Instant::now();
        let window = Duration::from_secs(10);
        let token = tokens.issue(
            UserData {
                id,
                name: "Alex".into(),
                team_id: None,
                role_id: None,
            },
            start,
        );
        tokens.connected(id);
        let end = start + Duration::from_secs(600);
        tokens.expire(end, window, window);
        assert_eq!(tokens.user(token).unwrap().id, id);
        tokens.disconnected(id, end);
        tokens.expire(end + window, window, window);
        assert!(tokens.user(token).is_none());
    }

    #[test]
    fn join_ticket_is_single_use_and_expires() {
        let mut tickets = JoinTickets::default();
        let now = Instant::now();
        let identity = TransportIdentity {
            id: Uuid::new_v4(),
            name: "Sam".into(),
        };
        let secret = tickets.issue(identity.clone(), now, Duration::from_secs(10));
        assert_eq!(
            tickets.consume(&secret, now + Duration::from_secs(5)),
            Some(identity.clone())
        );
        assert_eq!(tickets.consume(&secret, now + Duration::from_secs(5)), None);

        let expired = tickets.issue(identity, now, Duration::from_secs(10));
        assert_eq!(
            tickets.consume(&expired, now + Duration::from_secs(10)),
            None
        );
    }
}
