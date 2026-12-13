//! A series of rounds between two players: score, alternating starter, rematch votes and views.

use serde::{Deserialize, Serialize};

use crate::game::{Game, Mark, Move, MoveError, Outcome, Small};

/// Rounds won by each player, plus draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Score {
    #[serde(rename = "X")]
    pub x: u32,
    #[serde(rename = "O")]
    pub o: u32,
    pub draws: u32,
}

/// Which players asked for a rematch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Votes {
    #[serde(rename = "X")]
    pub x: bool,
    #[serde(rename = "O")]
    pub o: bool,
}

impl Votes {
    /// Returns whether `mark` voted.
    pub fn of(&self, mark: Mark) -> bool {
        match mark {
            Mark::X => self.x,
            Mark::O => self.o,
        }
    }

    fn set(&mut self, mark: Mark) {
        match mark {
            Mark::X => self.x = true,
            Mark::O => self.o = true,
        }
    }
}

/// Everything both players see; the host sends it to the guest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub cells: [[Option<Mark>; 9]; 9],
    pub small: [Small; 9],
    pub playable: [bool; 9],
    pub turn: Mark,
    pub last: Option<Move>,
    pub result: Outcome,
    pub score: Score,
    pub round: u32,
    pub votes: Votes,
}

/// Why a play was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayError {
    NotYourTurn,
    Illegal(MoveError),
}

/// The current round plus what carries over between rounds.
#[derive(Clone, Debug)]
pub struct Session {
    game: Game,
    score: Score,
    round: u32,
    votes: Votes,
}

impl Session {
    /// Starts round 1, with X playing first.
    pub fn new() -> Session {
        Session {
            game: Game::new(Mark::X),
            score: Score::default(),
            round: 1,
            votes: Votes::default(),
        }
    }

    /// Returns whose turn it is.
    pub fn turn(&self) -> Mark {
        self.game.turn()
    }

    /// Plays `mv` on behalf of `by` and counts the round once it ends.
    ///
    /// # Errors
    /// [`PlayError::NotYourTurn`] when `by` is not the player to move,
    /// [`PlayError::Illegal`] when the rules refuse the move.
    pub fn play(&mut self, by: Mark, mv: Move) -> Result<(), PlayError> {
        if self.game.outcome() == Outcome::Ongoing && by != self.game.turn() {
            return Err(PlayError::NotYourTurn);
        }
        self.game.play(mv).map_err(PlayError::Illegal)?;
        match self.game.outcome() {
            Outcome::Ongoing => {}
            Outcome::Win {
                winner: Mark::X, ..
            } => self.score.x += 1,
            Outcome::Win {
                winner: Mark::O, ..
            } => self.score.o += 1,
            Outcome::Draw => self.score.draws += 1,
        }
        Ok(())
    }

    /// Starts the next round if the current one is over; the starter alternates.
    ///
    /// # Returns
    /// Whether a new round started.
    pub fn next_round(&mut self) -> bool {
        if self.game.outcome() == Outcome::Ongoing {
            return false;
        }
        self.round += 1;
        let starter = if self.round % 2 == 1 {
            Mark::X
        } else {
            Mark::O
        };
        self.game = Game::new(starter);
        self.votes = Votes::default();
        true
    }

    /// Records `by`'s rematch vote once the round is over; the next round starts when both voted.
    ///
    /// # Returns
    /// Whether a new round started.
    pub fn vote_rematch(&mut self, by: Mark) -> bool {
        if self.game.outcome() == Outcome::Ongoing {
            return false;
        }
        self.votes.set(by);
        self.votes.x && self.votes.o && self.next_round()
    }

    /// Returns what both players see.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            cells: *self.game.cells(),
            small: *self.game.small(),
            playable: self.game.playable(),
            turn: self.game.turn(),
            last: self.game.last(),
            result: self.game.outcome(),
            score: self.score,
            round: self.round,
            votes: self.votes,
        }
    }
}

impl Default for Session {
    fn default() -> Self {
        Session::new()
    }
}

/// Role of this app in the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Local,
    Host,
    Guest,
}

/// Rematch votes from this app's point of view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Rematch {
    pub me: bool,
    pub peer: bool,
}

/// What the interface renders.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct View {
    pub mode: Mode,
    pub me: Option<Mark>,
    #[serde(flatten)]
    pub snapshot: Snapshot,
    pub rematch: Rematch,
}

impl View {
    /// Builds the view of a player holding `me` (`None` in local play).
    pub fn new(mode: Mode, me: Option<Mark>, snapshot: Snapshot) -> View {
        let rematch = match me {
            Some(mark) => Rematch {
                me: snapshot.votes.of(mark),
                peer: snapshot.votes.of(mark.other()),
            },
            None => Rematch {
                me: false,
                peer: false,
            },
        };
        View {
            mode,
            me,
            snapshot,
            rematch,
        }
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
