use std::time::{Duration, Instant};

use hashbrown::HashMap;
use neia_shared::{ResumeToken, UserData};
use uuid::Uuid;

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

impl std::fmt::Debug for ResumeTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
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
}
