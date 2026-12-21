// Release builds on Windows are GUI-subsystem binaries so double-clicking
// opens the window without a console. Linux builds keep the normal subsystem.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod checks;
mod checks_banner;
mod device_model;
mod devices_card;
mod helpers;
mod host;
mod layout;
mod macros;
mod nav_icons;
mod page_icons;
mod pages_layout;
mod pages_model;
mod pages_view;
mod palettes;
mod pc_name;
mod qr_plan;
mod right_column;
mod screens;
mod scroll;
mod sections;
mod settings;
mod settings_card;
mod sidebar;
mod support_details;
mod switch;
mod theme;
mod update_model;
mod update_ui;
mod update_worker;
mod updates_section;
mod widgets;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eframe::egui;
use tracing_subscriber::EnvFilter;

use crate::app::DeckApp;
use crate::helpers::default_data_dir;
use crate::host::LaunchConfig;

const USAGE: &str = "\
Open Deck: one-click desktop host for the browser client on phones and tablets

Usage: deck-desktop [OPTIONS]

Launching with no arguments starts Open Deck in live mode with your normal
data directory (`~/.local/share/deck` on Linux, `%LOCALAPPDATA%\\deck` on
Windows). The window shows a pairing QR code. Closing the window keeps the
host running in the background unless that is turned off in Settings. Quit
Open Deck stops it.

Options:
  --data-dir <PATH>  Use another data directory (config, macros, identity, devices, cache)
  --dev              Development only: simulated usage, sensors, and input; loopback default bind
  --bind <ADDR>      Listen address override, e.g. 0.0.0.0:47653 or 127.0.0.1:47653
  --minimized        Start the window minimised
  -h, --help         Show this help
";

#[derive(Debug, PartialEq, Eq)]
struct ParsedArgs {
    launch: LaunchConfig,
    help: bool,
}

fn parse_args<I>(args: I) -> Result<ParsedArgs, String>
where
    I: IntoIterator<Item = String>,
{
    let mut data_dir: Option<PathBuf> = None;
    let mut bind: Option<String> = None;
    let mut dev = false;
    let mut help = false;
    let mut minimized = false;
    let mut iter = args.into_iter();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--dev" => dev = true,
            "--minimized" => minimized = true,
            "-h" | "--help" => help = true,
            "--data-dir" => {
                let value = iter.next().ok_or("--data-dir needs a path")?;
                if value.trim().is_empty() {
                    return Err("--data-dir needs a non-empty path".to_string());
                }
                data_dir = Some(PathBuf::from(value));
            }
            "--bind" => {
                let value = iter
                    .next()
                    .ok_or("--bind needs an address like 0.0.0.0:47653")?;
                if value.trim().is_empty() {
                    return Err("--bind needs an address like 0.0.0.0:47653".to_string());
                }
                bind = Some(value.trim().to_string());
            }
            other if other.starts_with("--data-dir=") => {
                let value = &other["--data-dir=".len()..];
                if value.trim().is_empty() {
                    return Err("--data-dir needs a non-empty path".to_string());
                }
                data_dir = Some(PathBuf::from(value));
            }
            other if other.starts_with("--bind=") => {
                let value = other["--bind=".len()..].trim();
                if value.is_empty() {
                    return Err("--bind needs an address like 0.0.0.0:47653".to_string());
                }
                bind = Some(value.to_string());
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    Ok(ParsedArgs {
        launch: LaunchConfig {
            data_dir: data_dir.unwrap_or_else(default_data_dir),
            dev,
            bind,
            minimized,
        },
        help,
    })
}

/// Append host diagnostics to `deck-desktop.log` in the data directory. Nothing
/// is written to stdout/stderr, so a double-clicked GUI stays quiet. If the
/// file cannot be opened, logging is skipped.
fn init_logging(data_dir: &Path) {
    let _ = std::fs::create_dir_all(data_dir);
    let log_path = data_dir.join("deck-desktop.log");
    let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
    else {
        return;
    };
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .compact()
        .with_env_filter(filter)
        .with_writer(Mutex::new(file))
        .with_target(false)
        .with_ansi(false)
        .try_init();
}

/// Window and taskbar icon: the Open Deck mark, the same bytes as the header.
fn window_icon() -> egui::IconData {
    egui::IconData {
        rgba: theme::BRAND_MARK_RGBA.to_vec(),
        width: theme::BRAND_MARK_SIZE,
        height: theme::BRAND_MARK_SIZE,
    }
}

fn main() {
    let parsed = match parse_args(std::env::args().skip(1)) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("deck-desktop: {error}\n\n{USAGE}");
            std::process::exit(2);
        }
    };
    if parsed.help {
        println!("{USAGE}");
        return;
    }

    let launch = parsed.launch;
    init_logging(&launch.data_dir);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Open Deck")
            .with_app_id("deck-host")
            .with_inner_size([1120.0, 700.0])
            .with_min_inner_size([880.0, 560.0])
            .with_resizable(true)
            .with_icon(Arc::new(window_icon())),
        centered: true,
        ..Default::default()
    };
    let app_launch = launch.clone();
    let result = eframe::run_native(
        "Open Deck",
        options,
        Box::new(move |cc| Ok(Box::new(DeckApp::new(cc, app_launch)))),
    );
    if let Err(error) = result {
        tracing::error!(%error, "could not open the Open Deck window");
        eprintln!("deck-desktop: couldn't open the Open Deck window: {error}");
        std::process::exit(1);
    }
    tracing::info!("deck desktop window closed; host stopped");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<ParsedArgs, String> {
        parse_args(args.iter().map(|arg| (*arg).to_string()))
    }

    #[test]
    fn window_icon_uses_the_brand_mark_bytes() {
        let icon = window_icon();
        assert_eq!(icon.width, 256);
        assert_eq!(icon.height, 256);
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        assert_eq!(icon.rgba.as_slice(), theme::BRAND_MARK_RGBA);
    }

    #[test]
    fn no_arguments_selects_live_mode_and_standard_data_dir() {
        let parsed = parse(&[]).expect("parses");
        assert!(!parsed.help);
        assert!(!parsed.launch.dev);
        assert!(!parsed.launch.minimized);
        assert_eq!(parsed.launch.bind, None);
        assert_eq!(parsed.launch.data_dir, default_data_dir());
        assert!(parsed.launch.data_dir.ends_with("deck"));
    }

    #[test]
    fn parses_data_dir_dev_and_bind_in_both_forms() {
        let parsed = parse(&[
            "--dev",
            "--data-dir",
            "/tmp/deck test",
            "--bind",
            "127.0.0.1:47654",
        ])
        .expect("parses");
        assert!(parsed.launch.dev);
        assert_eq!(parsed.launch.data_dir, PathBuf::from("/tmp/deck test"));
        assert_eq!(parsed.launch.bind.as_deref(), Some("127.0.0.1:47654"));

        let parsed = parse(&["--data-dir=/tmp/x", "--bind=0.0.0.0:47653"]).expect("parses");
        assert!(!parsed.launch.dev);
        assert_eq!(parsed.launch.data_dir, PathBuf::from("/tmp/x"));
        assert_eq!(parsed.launch.bind.as_deref(), Some("0.0.0.0:47653"));
    }

    #[test]
    fn minimized_flag_is_a_bare_switch_and_combines_with_other_options() {
        let parsed = parse(&["--minimized"]).expect("parses");
        assert!(parsed.launch.minimized);
        assert!(!parsed.launch.dev);

        let parsed = parse(&["--dev", "--minimized", "--data-dir=/tmp/x"]).expect("parses");
        assert!(parsed.launch.minimized);
        assert!(parsed.launch.dev);
        assert_eq!(parsed.launch.data_dir, PathBuf::from("/tmp/x"));
        assert!(parse(&["--minimized=yes"]).is_err());
    }

    #[test]
    fn usage_documents_the_minimized_flag() {
        assert!(USAGE.contains("--minimized"));
        assert!(USAGE.contains("Quit"));
    }

    #[test]
    fn help_and_errors_are_handled_without_starting_a_host() {
        assert!(parse(&["--help"]).expect("parses").help);
        assert!(parse(&["-h"]).expect("parses").help);
        assert!(parse(&["--bogus"]).is_err());
        assert!(parse(&["--data-dir"]).is_err());
        assert!(parse(&["--bind"]).is_err());
        assert!(parse(&["--bind="]).is_err());
        assert!(parse(&["--data-dir="]).is_err());
    }
}
