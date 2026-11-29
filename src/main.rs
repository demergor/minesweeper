mod cli;
mod field;

use std::io::{self, Write};

use crossterm::{
    self,
    cursor::{Hide, MoveTo, Show},
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent,
        MouseButton, MouseEventKind,
    },
    execute,
    style::{
        Attribute::{Bold, Dim, Italic, Reset},
        Color::{Green, Red},
        Print, SetAttribute, SetForegroundColor,
    },
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};

use crate::cli::query_opts;

const OFFSET: usize = 6;

fn main() -> io::Result<()> {
    std::panic::set_hook(Box::new(|panic_info| {
        let _ = terminal::disable_raw_mode();
        let _ = execute!(
            std::io::stdout(),
            LeaveAlternateScreen,
            DisableMouseCapture,
            Show
        );

        eprintln!("{panic_info}");
    }));

    let mut out = io::stdout();
    execute!(out, EnterAlternateScreen)?;
    let (mut gwidth, mut gheight, mut gbomb_density) = (
        Option::<usize>::None,
        Option::<usize>::None,
        Option::<usize>::None,
    );
    let program_start = std::time::Instant::now();

    let mut run = true;
    while run {
        execute!(
            out,
            MoveTo(0, 0),
            Clear(ClearType::All),
            DisableMouseCapture,
            Show,
        )?;
        terminal::disable_raw_mode()?;

        let mut field = if let (Some(_), Some(_), Some(_)) =
            (gwidth, gheight, gbomb_density)
        {
            field::Field::new(gwidth.unwrap(), gheight.unwrap(), gbomb_density.unwrap())
        } else {
            execute!(
                out,
                SetAttribute(Italic),
                SetAttribute(Dim),
                Print(concat!(
                    "Ingame controls:\r\n",
                    "-- ESCAPE: quit game\r\n",
                    "-- ENTER: reveal currently hovered cell\r\n",
                    "-- SPACE: (un)assert currently hovered cell\r\n\n",
                    "-- Left click: reveal cell\r\n",
                    "-- Right click: (un)flag cell\r\n",
                    "-- Middle click: (un)assert cell (prevents accidental clicks)\r\n\n",
                    "(Non-numeric input terminates)\r\n"
                )),
                SetAttribute(Reset),
            )?;

            let (Some(width), Some(height), Some(bomb_density)) = query_opts()? else {
                break;
            };

            gwidth = Some(width);
            gheight = Some(height);
            gbomb_density = Some(bomb_density);

            field::Field::new(width, height, bomb_density)
        };

        terminal::enable_raw_mode()?;
        execute!(
            out,
            Hide,
            EnableMouseCapture,
            MoveTo(0, 0),
            Clear(ClearType::All),
            Print(&field),
        )?;

        let mut status = GameStatus::Running;
        let mut start: Option<std::time::Instant> = None;

        while status == GameStatus::Running {
            let (elapsed_hours, elapsed_minutes, elapsed_secs) =
                if let Some(start) = start {
                    seconds_to_hms(start.elapsed().as_secs())
                } else {
                    (0, 0, 0)
                };

            print!(
                "\x1b[{}H{}h {}m {}s",
                field.render_height(),
                elapsed_hours,
                elapsed_minutes,
                elapsed_secs,
            );
            out.flush()?;

            if !event::poll(std::time::Duration::from_millis(1000))? {
                continue;
            }

            match event::read()? {
                Event::Key(KeyEvent {
                    code: event::KeyCode::Esc,
                    ..
                }) => {
                    run = false;
                    break;
                }
                Event::Key(KeyEvent {
                    code: event::KeyCode::Enter,
                    ..
                }) => {
                    start.get_or_insert(std::time::Instant::now());
                    status = field.reveal_hovered()
                }
                Event::Key(KeyEvent {
                    code: event::KeyCode::Char(' '),
                    ..
                }) => status = field.toggle_flag_hovered(true),
                Event::Mouse(mouse) => {
                    let col: usize = mouse.column as usize;
                    let row: usize = mouse.row as usize;

                    match mouse.kind {
                        MouseEventKind::Down(MouseButton::Left) => {
                            start.get_or_insert(std::time::Instant::now());
                            status = field.reveal(col, row);
                        }
                        MouseEventKind::Down(MouseButton::Right) => {
                            field.toggle_flag(col, row, false);
                        }
                        MouseEventKind::Down(MouseButton::Middle) => {
                            field.toggle_flag(col, row, true);
                        }
                        MouseEventKind::Moved => field.hover(col, row),
                        _ => {}
                    }
                }
                _ => {}
            }

            execute!(out, MoveTo(0, 0), Print(&field))?;
            field.undirty();

            if status == GameStatus::Running {
                continue;
            }

            if status == GameStatus::Won {
                execute!(
                    out,
                    SetAttribute(Bold),
                    SetForegroundColor(Green),
                    Print("\r\n\nYOU WON!"),
                    SetAttribute(Reset),
                )?;
            } else {
                execute!(
                    out,
                    SetAttribute(Bold),
                    SetForegroundColor(Red),
                    Print("\r\n\nYOU LOST!"),
                    SetAttribute(Reset),
                )?;
            }

            execute!(
                out,
                SetAttribute(Italic),
                SetAttribute(Dim),
                Print("\n\rPress 'r' to replay, any other key to start over"),
                SetAttribute(Reset),
            )?;

            loop {
                match event::read()? {
                    Event::Key(KeyEvent {
                        code: KeyCode::Char('r'),
                        ..
                    }) => break,
                    Event::Key(_) => {
                        gwidth = None;
                        gheight = None;
                        gbomb_density = None;
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    terminal::disable_raw_mode()?;
    execute!(out, LeaveAlternateScreen, DisableMouseCapture, Show)?;
    let (h, m, s) = seconds_to_hms(program_start.elapsed().as_secs());
    println!("Your minesweeper session lasted {h} hours, {m} minutes, {s} seconds");

    Ok(())
}

#[derive(Eq, PartialEq)]
pub enum GameStatus {
    Running,
    Over,
    Won,
}

fn seconds_to_hms(mut seconds: u64) -> (u64, u64, u64) {
    let mut minutes = seconds / 60;
    seconds %= 60;
    let hours = minutes / 60;
    minutes %= 60;

    (hours, minutes, seconds)
}
