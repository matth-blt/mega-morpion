//! Rules of ultimate tic-tac-toe: nine small boards inside a big one.

use serde::{Deserialize, Serialize};

/// The eight winning lines of a 3×3 grid, as cell indices.
pub const LINES: [[usize; 3]; 8] = [
    [0, 1, 2],
    [3, 4, 5],
    [6, 7, 8],
    [0, 3, 6],
    [1, 4, 7],
    [2, 5, 8],
    [0, 4, 8],
    [2, 4, 6],
];

/// A player's symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    X,
    O,
}

impl Mark {
    /// Returns the opponent's symbol.
    pub fn other(self) -> Mark {
        match self {
            Mark::X => Mark::O,
            Mark::O => Mark::X,
        }
    }
}

/// State of one small board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Small {
    #[serde(rename = "open")]
    Open,
    X,
    O,
    #[serde(rename = "draw")]
    Draw,
}

impl Small {
    /// Returns the state of a small board won by `mark`.
    pub fn won_by(mark: Mark) -> Small {
        match mark {
            Mark::X => Small::X,
            Mark::O => Small::O,
        }
    }

    /// Returns who won this small board, if anyone.
    pub fn winner(self) -> Option<Mark> {
        match self {
            Small::X => Some(Mark::X),
            Small::O => Some(Mark::O),
            Small::Open | Small::Draw => None,
        }
    }
}

/// A move: `cell` inside small board `board`, both 0–8, read left to right then top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub board: usize,
    pub cell: usize,
}

/// Result of the whole game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Outcome {
    Ongoing,
    Win { winner: Mark, line: [usize; 3] },
    Draw,
}

/// Why a move was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveError {
    GameOver,
    OutOfRange,
    BoardClosed,
    WrongBoard,
    CellTaken,
}

/// One round of ultimate tic-tac-toe.
#[derive(Clone, Debug)]
pub struct Game {
    cells: [[Option<Mark>; 9]; 9],
    small: [Small; 9],
    target: Option<usize>,
    turn: Mark,
    last: Option<Move>,
    outcome: Outcome,
}

impl Game {
    /// Creates an empty game where `starter` plays first, anywhere.
    pub fn new(starter: Mark) -> Game {
        Game {
            cells: [[None; 9]; 9],
            small: [Small::Open; 9],
            target: None,
            turn: starter,
            last: None,
            outcome: Outcome::Ongoing,
        }
    }

    pub fn cells(&self) -> &[[Option<Mark>; 9]; 9] {
        &self.cells
    }

    pub fn small(&self) -> &[Small; 9] {
        &self.small
    }

    pub fn turn(&self) -> Mark {
        self.turn
    }

    pub fn last(&self) -> Option<Move> {
        self.last
    }

    pub fn outcome(&self) -> Outcome {
        self.outcome
    }

    /// Returns, for each small board, whether the player to move may play in it.
    pub fn playable(&self) -> [bool; 9] {
        std::array::from_fn(|board| {
            self.outcome == Outcome::Ongoing
                && self.small[board] == Small::Open
                && self.target.is_none_or(|target| target == board)
        })
    }

    /// Plays `mv` for the player to move.
    ///
    /// # Errors
    /// Returns a [`MoveError`] and leaves the game unchanged when the move is illegal.
    pub fn play(&mut self, mv: Move) -> Result<(), MoveError> {
        if self.outcome != Outcome::Ongoing {
            return Err(MoveError::GameOver);
        }
        if mv.board > 8 || mv.cell > 8 {
            return Err(MoveError::OutOfRange);
        }
        if self.small[mv.board] != Small::Open {
            return Err(MoveError::BoardClosed);
        }
        if self.target.is_some_and(|target| target != mv.board) {
            return Err(MoveError::WrongBoard);
        }
        if self.cells[mv.board][mv.cell].is_some() {
            return Err(MoveError::CellTaken);
        }

        let board = &mut self.cells[mv.board];
        board[mv.cell] = Some(self.turn);
        if let Some((mark, _)) = find_line(board, |cell| *cell) {
            self.small[mv.board] = Small::won_by(mark);
        } else if board.iter().all(Option::is_some) {
            self.small[mv.board] = Small::Draw;
        }

        self.target = (self.small[mv.cell] == Small::Open).then_some(mv.cell);
        self.last = Some(mv);
        self.turn = self.turn.other();
        self.outcome = if let Some((winner, line)) = find_line(&self.small, |small| small.winner())
        {
            Outcome::Win { winner, line }
        } else if self.small.iter().all(|small| *small != Small::Open) {
            Outcome::Draw
        } else {
            Outcome::Ongoing
        };
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn from_parts(
        cells: [[Option<Mark>; 9]; 9],
        small: [Small; 9],
        target: Option<usize>,
        turn: Mark,
    ) -> Game {
        Game {
            cells,
            small,
            target,
            turn,
            last: None,
            outcome: Outcome::Ongoing,
        }
    }
}

fn find_line<T>(slots: &[T; 9], owner: impl Fn(&T) -> Option<Mark>) -> Option<(Mark, [usize; 3])> {
    LINES.iter().find_map(|line| {
        let mark = owner(&slots[line[0]])?;
        let full = line[1..].iter().all(|&i| owner(&slots[i]) == Some(mark));
        full.then_some((mark, *line))
    })
}

#[cfg(test)]
#[path = "game_tests.rs"]
mod tests;
