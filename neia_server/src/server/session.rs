use std::time::Instant;

use hashbrown::HashMap;
use neia_shared::game::config::GameConfig;
use neia_shared::game::lobby::{LobbyConfig, LobbyState};
use neia_shared::game::state::GameState;
use neia_shared::server::DeltaData;
use neia_shared::{ServerError, SessionSnapshot, Team, invalid_state};

/// Game session — actual running game.
#[derive(Debug)]
pub struct GameSession {
    pub config: GameConfig,
    pub teams: HashMap<u8, Team>,
    pub state: GameState,
    pub started_at: Instant,
}

/// Session lifecycle state machine.
#[derive(Debug)]
pub enum SessionState {
    /// Lobby phase — players can join, game not started.
    Lobby(Box<LobbyState>),
    /// Game is actively running.
    InGame(Box<GameSession>),
    /// Game finished, showing results.
    Finished {
        config: GameConfig,
        ended_at: Instant,
    },
}

impl SessionState {
    pub fn new_lobby(_config: GameConfig, lobby_config: LobbyConfig) -> Self {
        SessionState::Lobby(Box::new(LobbyState::new(lobby_config)))
    }

    pub fn team_for_join(
        &self,
        rules: &LobbyConfig,
        requested: Option<u8>,
    ) -> Result<Option<u8>, ServerError> {
        match self {
            Self::Lobby(lobby) => {
                if lobby.player_count() >= rules.max_players {
                    return Err(invalid_state!("Lobby is full"));
                }
                Ok(rules.team_for_join(
                    &lobby.teams,
                    requested,
                    lobby.players.values().map(|p| p.team_id),
                )?)
            }
            Self::InGame(game) => {
                if game.state.players.len() >= rules.max_players {
                    return Err(invalid_state!("Game is full"));
                }
                Ok(rules.team_for_join(
                    &game.teams,
                    requested,
                    game.state.players.values().map(|p| p.team_id),
                )?)
            }
            Self::Finished { .. } => Err(invalid_state!("Game is finished")),
        }
    }

    pub fn snapshot(&self) -> Result<SessionSnapshot, ServerError> {
        fn teams_by_id(teams: &HashMap<u8, Team>) -> Vec<Team> {
            let mut teams: Vec<_> = teams.values().cloned().collect();
            teams.sort_unstable_by_key(|team| team.id);
            teams
        }

        match self {
            Self::Lobby(lobby) => {
                let mut players: Vec<_> = lobby.players.values().cloned().collect();
                players.sort_unstable_by_key(|p| p.id);
                Ok(SessionSnapshot::Lobby {
                    config: lobby.lobby_config.clone(),
                    teams: teams_by_id(&lobby.teams),
                    players,
                })
            }
            Self::InGame(game) => {
                let mut players: Vec<_> = game.state.players.values().cloned().collect();
                players.sort_unstable_by_key(|p| p.id);
                Ok(SessionSnapshot::InGame {
                    config: game.config.clone(),
                    teams: teams_by_id(&game.teams),
                    players,
                })
            }
            Self::Finished { .. } => Err(invalid_state!("Game is finished")),
        }
    }

    /// Called every tick while in InGame. Returns deltas produced by game logic.
    pub fn tick(&mut self, _dt: f32, current_tick: u64) -> Vec<DeltaData> {
        if let Self::InGame(game) = self {
            game.state.current_tick = current_tick;
        }
        vec![]
    }

    /// Transition from Lobby to InGame.
    /// Validates lobby state, then converts LobbyPlayers into Players.
    pub fn start_game(
        &mut self,
        config: GameConfig,
        _current_tick: u64,
    ) -> Result<Vec<DeltaData>, ServerError> {
        let lobby = match self {
            SessionState::Lobby(lobby) => lobby,
            _ => return Err(invalid_state!("Cannot start game: not in lobby")),
        };

        // Validate lobby is ready
        lobby.can_start().map_err(ServerError::from)?;

        // Convert lobby players into game players
        let mut players = HashMap::new();
        for (id, lp) in lobby.players.drain() {
            players.insert(id, lp.into_player());
        }

        let game_state = GameState {
            current_tick: 0,
            players,
        };

        let session = GameSession {
            config,
            teams: std::mem::take(&mut lobby.teams),
            state: game_state,
            started_at: Instant::now(),
        };

        *self = SessionState::InGame(Box::new(session));

        // Return deltas (game-specific startup deltas added by caller)
        Ok(vec![])
    }

    /// Get mutable reference to lobby state, or error if not in Lobby.
    pub fn as_lobby_mut(&mut self) -> Result<&mut LobbyState, ServerError> {
        match self {
            SessionState::Lobby(lobby) => Ok(lobby),
            _ => Err(invalid_state!("Not in lobby state")),
        }
    }

    /// Get mutable reference to game session, or error if not InGame.
    pub fn as_game_mut(&mut self) -> Result<&mut GameSession, ServerError> {
        match self {
            SessionState::InGame(game) => Ok(game),
            _ => Err(invalid_state!("Not in game state")),
        }
    }
}
