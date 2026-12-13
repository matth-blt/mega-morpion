use super::*;

fn row(pattern: &str) -> [Option<Mark>; 9] {
    let marks: Vec<Option<Mark>> = pattern
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            'X' => Some(Mark::X),
            'O' => Some(Mark::O),
            _ => None,
        })
        .collect();
    marks.try_into().expect("pattern must hold 9 cells")
}

fn play_all(game: &mut Game, moves: &[(usize, usize)]) {
    for &(board, cell) in moves {
        game.play(Move { board, cell })
            .unwrap_or_else(|e| panic!("move ({board}, {cell}) refused: {e:?}"));
    }
}

#[test]
fn new_game_lets_starter_play_anywhere() {
    let game = Game::new(Mark::X);
    assert_eq!(game.turn(), Mark::X);
    assert_eq!(game.playable(), [true; 9]);
    assert_eq!(game.outcome(), Outcome::Ongoing);
}

#[test]
fn move_sends_opponent_to_matching_board() {
    let mut game = Game::new(Mark::X);
    play_all(&mut game, &[(4, 2)]);
    assert_eq!(game.cells()[4][2], Some(Mark::X));
    assert_eq!(game.turn(), Mark::O);
    assert_eq!(game.last(), Some(Move { board: 4, cell: 2 }));
    let mut expected = [false; 9];
    expected[2] = true;
    assert_eq!(game.playable(), expected);
}

#[test]
fn move_outside_target_board_is_refused() {
    let mut game = Game::new(Mark::X);
    play_all(&mut game, &[(4, 2)]);
    assert_eq!(
        game.play(Move { board: 5, cell: 0 }),
        Err(MoveError::WrongBoard)
    );
    assert_eq!(game.turn(), Mark::O);
}

#[test]
fn taken_cell_is_refused() {
    let mut game = Game::new(Mark::X);
    play_all(&mut game, &[(4, 2), (2, 4)]);
    assert_eq!(
        game.play(Move { board: 4, cell: 2 }),
        Err(MoveError::CellTaken)
    );
}

#[test]
fn out_of_range_move_is_refused() {
    let mut game = Game::new(Mark::X);
    assert_eq!(
        game.play(Move { board: 9, cell: 0 }),
        Err(MoveError::OutOfRange)
    );
    assert_eq!(
        game.play(Move { board: 0, cell: 9 }),
        Err(MoveError::OutOfRange)
    );
}

#[test]
fn won_board_closes_and_gives_free_move() {
    let mut game = Game::new(Mark::X);
    play_all(&mut game, &[(0, 1), (1, 0), (0, 2), (2, 0), (0, 0)]);
    assert_eq!(game.small()[0], Small::X);
    let mut expected = [true; 9];
    expected[0] = false;
    assert_eq!(game.playable(), expected);
    assert_eq!(
        game.play(Move { board: 0, cell: 5 }),
        Err(MoveError::BoardClosed)
    );
    assert_eq!(game.play(Move { board: 5, cell: 5 }), Ok(()));
}

#[test]
fn full_board_without_line_is_a_draw() {
    let mut cells = [[None; 9]; 9];
    cells[4] = row("XOX XOO OX.");
    let mut game = Game::from_parts(cells, [Small::Open; 9], Some(4), Mark::X);
    play_all(&mut game, &[(4, 8)]);
    assert_eq!(game.small()[4], Small::Draw);
    assert_eq!(game.outcome(), Outcome::Ongoing);
}

#[test]
fn three_won_boards_in_a_row_win_the_game() {
    let mut cells = [[None; 9]; 9];
    cells[2] = row("XX. ... ...");
    let mut small = [Small::Open; 9];
    small[0] = Small::X;
    small[1] = Small::X;
    let mut game = Game::from_parts(cells, small, Some(2), Mark::X);
    play_all(&mut game, &[(2, 2)]);
    assert_eq!(
        game.outcome(),
        Outcome::Win {
            winner: Mark::X,
            line: [0, 1, 2]
        }
    );
    assert_eq!(game.playable(), [false; 9]);
    assert_eq!(
        game.play(Move { board: 5, cell: 0 }),
        Err(MoveError::GameOver)
    );
}

#[test]
fn no_open_board_and_no_line_is_a_draw() {
    let mut cells = [[None; 9]; 9];
    cells[8] = row("XOX XOO OX.");
    let small = [
        Small::X,
        Small::O,
        Small::X,
        Small::X,
        Small::O,
        Small::O,
        Small::O,
        Small::X,
        Small::Open,
    ];
    let mut game = Game::from_parts(cells, small, Some(8), Mark::X);
    play_all(&mut game, &[(8, 8)]);
    assert_eq!(game.small()[8], Small::Draw);
    assert_eq!(game.outcome(), Outcome::Draw);
}

#[test]
fn states_serialize_as_the_interface_expects() {
    let win = Outcome::Win {
        winner: Mark::O,
        line: [2, 4, 6],
    };
    assert_eq!(
        serde_json::to_value(win).unwrap(),
        serde_json::json!({ "kind": "win", "winner": "O", "line": [2, 4, 6] })
    );
    assert_eq!(
        serde_json::to_value(Outcome::Ongoing).unwrap(),
        serde_json::json!({ "kind": "ongoing" })
    );
    assert_eq!(
        serde_json::to_value([Small::Open, Small::X, Small::Draw]).unwrap(),
        serde_json::json!(["open", "X", "draw"])
    );
}
