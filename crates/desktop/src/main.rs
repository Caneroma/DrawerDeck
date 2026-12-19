// Release builds on Windows are GUI-subsystem binaries so double-clicking
// opens the window without a console. Linux builds keep the normal subsystem.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod helpers;
mod host;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eframe::egui;
use tracing_subscriber::EnvFilter;

use crate::app::DeckApp;
use crate::helpers::default_data_dir;
use crate::host::LaunchConfig;

const USAGE: &str = "\
Deck Host — one-click desktop host for the Deck Android app

Usage: deck-desktop [OPTIONS]

Launching with no arguments starts Deck Host in live mode with your normal
data directory (`~/.local/share/deck` on Linux, `%LOCALAPPDATA%\\deck` on
Windows). The window shows a pairing QR code; closing it stops the host.

Options:
  --data-dir <PATH>  Use another data directory (config, macros, identity, devices, cache)
  --dev              Development only: simulated usage, sensors, and input; loopback default bind
  --bind <ADDR>      Listen address override, e.g. 0.0.0.0:47653 or 127.0.0.1:47653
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
    let mut iter = args.into_iter();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--dev" => dev = true,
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

/// Window/taskbar icon drawn in code: dark rounded tile with three teal bars.
fn make_icon() -> egui::IconData {
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];
    let bars = [
        (14.0_f32, 24.0_f32, 18.0_f32, 50.0_f32),
        (28.0, 36.0, 14.0, 50.0),
        (42.0, 50.0, 14.0, 38.0),
    ];
    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let in_tile = rounded_rect_contains(px, py, 2.0, 2.0, 60.0, 60.0, 14.0);
            if !in_tile {
                continue;
            }
            let mut color = [15_u8, 27, 36, 255];
            let on_border = !rounded_rect_contains(px, py, 4.0, 4.0, 56.0, 56.0, 12.0);
            if on_border {
                color = [36, 92, 90, 255];
            }
            for (y0, y1, x0, x1) in bars {
                if px >= x0 && px <= x1 && py >= y0 && py <= y1 {
                    let edge = rounded_rect_contains(px, py, x0, y0, x1, y1, 4.0);
                    if edge {
                        color = [94, 234, 212, 255];
                    }
                }
            }
            let index = (y * size + x) * 4;
            rgba[index..index + 4].copy_from_slice(&color);
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

fn rounded_rect_contains(
    px: f32,
    py: f32,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    radius: f32,
) -> bool {
    if px < x0 || px > x1 || py < y0 || py > y1 {
        return false;
    }
    let cx = px.clamp(x0 + radius, x1 - radius);
    let cy = py.clamp(y0 + radius, y1 - radius);
    let dx = px - cx;
    let dy = py - cy;
    dx * dx + dy * dy <= radius * radius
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
            .with_title("Deck Host")
            .with_app_id("deck-host")
            .with_inner_size([560.0, 840.0])
            .with_min_inner_size([460.0, 660.0])
            .with_resizable(true)
            .with_icon(Arc::new(make_icon())),
        centered: true,
        ..Default::default()
    };
    let app_launch = launch.clone();
    let result = eframe::run_native(
        "Deck Host",
        options,
        Box::new(move |cc| Ok(Box::new(DeckApp::new(cc, app_launch)))),
    );
    if let Err(error) = result {
        tracing::error!(%error, "could not open the Deck Host window");
        eprintln!("deck-desktop: couldn't open the Deck Host window: {error}");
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
    fn no_arguments_selects_live_mode_and_standard_data_dir() {
        let parsed = parse(&[]).expect("parses");
        assert!(!parsed.help);
        assert!(!parsed.launch.dev);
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
