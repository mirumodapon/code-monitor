use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::Parser;
use code_monitor::app::App;
use code_monitor::scan::{Scanner, Snapshot};
use code_monitor::{ui, watch};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event as TermEvent, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{self, EnterAlternateScreen};

const REDRAW_INTERVAL: Duration = Duration::from_millis(500);
const INPUT_POLL_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Parser)]
#[command(name = "cm", version, about = "Live line-of-code dashboard for a project directory")]
struct Args {
    #[arg(default_value = ".")]
    path: PathBuf,
}

enum Event {
    ScanStarted,
    Scanned(Snapshot),
}

fn main() -> Result<()> {
    let args = Args::parse();
    let root = args
        .path
        .canonicalize()
        .with_context(|| format!("cannot open {}", args.path.display()))?;
    anyhow::ensure!(root.is_dir(), "{} is not a directory", root.display());

    let (events, inbox) = mpsc::channel();
    let scan_requests = spawn_scanner(root.clone(), events);

    let watch_requests = scan_requests.clone();
    let watcher = watch::watch(root.clone(), move || {
        let _ = watch_requests.send(());
    });
    let mut app = App::new(root);
    app.watching = watcher.is_ok();

    let mut terminal = ratatui::init();
    let result = run(&mut terminal, app, &inbox, &scan_requests);
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal, mut app: App, inbox: &Receiver<Event>, scan: &Sender<()>) -> Result<()> {
    let mut last_draw: Option<Instant> = None;
    loop {
        if last_draw.is_none_or(|at| at.elapsed() >= REDRAW_INTERVAL) {
            terminal.draw(|frame| ui::draw(frame, &mut app, Instant::now()))?;
            last_draw = Some(Instant::now());
        }
        if event::poll(INPUT_POLL_INTERVAL)? {
            if let TermEvent::Key(key) = event::read()? {
                match handle_key(&mut app, key, scan) {
                    Flow::Continue => {}
                    Flow::Suspend => suspend(terminal)?,
                    Flow::Quit => return Ok(()),
                }
            }
            last_draw = None;
        }
        loop {
            match inbox.try_recv() {
                Ok(Event::ScanStarted) => app.scanning = true,
                Ok(Event::Scanned(snapshot)) => app.apply_snapshot(snapshot, Instant::now()),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
            last_draw = None;
        }
    }
}

#[derive(PartialEq, Eq)]
enum Flow {
    Continue,
    Suspend,
    Quit,
}

fn handle_key(app: &mut App, key: KeyEvent, scan: &Sender<()>) -> Flow {
    if key.kind != KeyEventKind::Press {
        return Flow::Continue;
    }
    match key.code {
        KeyCode::Char('q') => return Flow::Quit,
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Flow::Quit,
        KeyCode::Char('z') if key.modifiers.contains(KeyModifiers::CONTROL) => return Flow::Suspend,
        KeyCode::Up | KeyCode::Char('k') => app.move_selection(-1),
        KeyCode::Down | KeyCode::Char('j') => app.move_selection(1),
        KeyCode::PageUp => app.move_selection(-10),
        KeyCode::PageDown => app.move_selection(10),
        KeyCode::Home | KeyCode::Char('g') => app.select_first(),
        KeyCode::End | KeyCode::Char('G') => app.select_last(),
        KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => app.enter(),
        KeyCode::Esc | KeyCode::Backspace | KeyCode::Left | KeyCode::Char('h') => app.back(),
        KeyCode::Tab | KeyCode::BackTab => app.focus_next(),
        KeyCode::Char('s') => app.cycle_sort(),
        KeyCode::Char('S') => app.reverse_sort(),
        KeyCode::Char('x') => app.reset_session(),
        KeyCode::Char('r') => {
            let _ = scan.send(());
        }
        _ => {}
    }
    Flow::Continue
}

#[cfg(unix)]
fn suspend(terminal: &mut DefaultTerminal) -> Result<()> {
    ratatui::restore();
    // SAFETY: raise only sends a signal to this process; SIGTSTP stops it until SIGCONT.
    unsafe { libc::raise(libc::SIGTSTP) };
    terminal::enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen)?;
    terminal.clear()?;
    Ok(())
}

#[cfg(not(unix))]
fn suspend(_terminal: &mut DefaultTerminal) -> Result<()> {
    Ok(())
}

fn spawn_scanner(root: PathBuf, events: Sender<Event>) -> Sender<()> {
    let (requests, pending) = mpsc::channel::<()>();
    requests.send(()).expect("receiver is alive");
    thread::spawn(move || {
        let mut scanner = Scanner::new(root);
        while pending.recv().is_ok() {
            while pending.try_recv().is_ok() {}
            if events.send(Event::ScanStarted).is_err() {
                return;
            }
            if events.send(Event::Scanned(scanner.scan())).is_err() {
                return;
            }
        }
    });
    requests
}
