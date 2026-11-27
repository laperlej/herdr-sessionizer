mod app;
mod config;
mod dirlist;
mod filter;
mod herdr;
mod layout;
mod paths;
mod scan;
mod textinput;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{self, Event, KeyEventKind};

use app::{Action, App};
use config::Config;
use herdr::Client;
use layout::Layout;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const PICKER_ENTRYPOINT: &str = "picker";
/// Agent badges follow live state while the picker is open.
const REFRESH: Duration = Duration::from_secs(1);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        None => picker(),
        Some("--open") => open_popup(),
        Some("--version" | "-V") => {
            println!("herdr-sessionizer {VERSION}");
            Ok(())
        }
        Some(other) => Err(format!(
            "unknown argument {other}\nusage: herdr-sessionizer [--open | --version]"
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("herdr-sessionizer: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Keybindings can only invoke plugin actions, so the action asks herdr for the popup.
fn open_popup() -> Result<(), String> {
    let plugin_id = std::env::var("HERDR_PLUGIN_ID")
        .map_err(|_| "HERDR_PLUGIN_ID is not set: run this as a herdr plugin action")?;
    Client::from_env()?.open_popup(&plugin_id, PICKER_ENTRYPOINT)
}

fn picker() -> Result<(), String> {
    let config_dir = std::env::var_os("HERDR_PLUGIN_CONFIG_DIR").map(PathBuf::from);
    let config = Config::load(config_dir.as_deref());
    let client = Client::from_env()?;
    let mut app = match &config {
        Ok(config) => App::new(scan::candidate_dirs(
            &config.root_dirs(),
            &config.individual_dirs(),
        )),
        Err(_) => App::default(),
    };
    if let Err(error) = &config {
        app.set_error(Some(error.clone()));
    }
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &mut app, &client, config.ok().as_ref());
    ratatui::restore();
    result
}

fn run(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut App,
    client: &Client,
    config: Option<&Config>,
) -> Result<(), String> {
    let mut refreshed: Option<Instant> = None;
    loop {
        if refreshed.is_none_or(|at| at.elapsed() >= REFRESH) {
            if let Ok(workspaces) = client.workspaces() {
                app.set_workspaces(workspaces);
            }
            refreshed = Some(Instant::now());
        }
        terminal
            .draw(|frame| app.render(frame))
            .map_err(|e| e.to_string())?;
        if !event::poll(REFRESH).map_err(|e| e.to_string())? {
            continue;
        }
        let Event::Key(key) = event::read().map_err(|e| e.to_string())? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        match app.handle_key(key) {
            Action::None => {}
            Action::Quit => return Ok(()),
            Action::Open(dir) => match open(client, config, &dir) {
                Ok(()) => return Ok(()),
                Err(error) => app.set_error(Some(error)),
            },
        }
    }
}

fn open(client: &Client, config: Option<&Config>, dir: &Path) -> Result<(), String> {
    let folder_layout = match config {
        Some(config) if config.folder_layouts => Layout::from_folder(dir)?,
        _ => None,
    };
    let layout = folder_layout
        .as_ref()
        .or_else(|| config.and_then(Config::default_layout));
    client.open_folder(dir, &paths::workspace_name(dir), layout)
}
