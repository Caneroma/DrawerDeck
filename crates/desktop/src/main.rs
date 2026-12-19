// Release builds on Windows are GUI-subsystem binaries so double-clicking
// opens the window without a console. Linux builds keep the normal subsystem.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod checks;
mod devices_card;
mod helpers;
mod host;
mod layout;
mod left_column;
mod palettes;
mod right_column;
mod settings;
mod settings_card;
mod theme;
mod widgets;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eframe::egui;
use tracing_subscriber::EnvFilter;

use crate::app::DeckApp;
use crate::helpers::default_data_dir;
use crate::host::LaunchConfig;

const USAGE: &str = "\
Deck Host: one-click desktop host for the Deck Android app

Usage: deck-desktop [OPTIONS]

Launching with no arguments starts Deck Host in live mode with your normal
data directory (`~/.local/share/deck` on Linux, `%LOCALAPPDATA%\\deck` on
Windows). The window shows a pairing QR code. Closing the window keeps the
host running in the background unless that is turned off in Settings. Quit
Deck Host stops it.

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

/// Window and taskbar icon drawn in code: the Deck key mark on an ink tile,
/// supersampled 4 by 4 for smooth edges.
fn make_icon() -> egui::IconData {
    const SIZE: usize = 256;
    const SAMPLES: usize = 4;
    let scale = theme::MARK_UNITS / SIZE as f32;
    let total = (SAMPLES * SAMPLES) as u32;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut sum = [0u32; 3];
            let mut inside = 0u32;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let ux = (x as f32 + (sx as f32 + 0.5) / SAMPLES as f32) * scale;
                    let uy = (y as f32 + (sy as f32 + 0.5) / SAMPLES as f32) * scale;
                    if let Some(color) = theme::mark_color_at(ux, uy) {
                        inside += 1;
                        sum[0] += u32::from(color.r());
                        sum[1] += u32::from(color.g());
                        sum[2] += u32::from(color.b());
                    }
                }
            }
            if inside == 0 {
                continue;
            }
            let index = (y * SIZE + x) * 4;
            for channel in 0..3 {
                rgba[index + channel] = ((sum[channel] + inside / 2) / inside) as u8;
            }
            rgba[index + 3] = ((inside * 255 + total / 2) / total) as u8;
        }
    }
    egui::IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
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
            .with_title("Deck Host")
            .with_app_id("deck-host")
            .with_inner_size([1120.0, 700.0])
            .with_min_inner_size([880.0, 560.0])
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
    fn icon_is_256_square_with_transparent_corners_and_a_lime_top_right_key() {
        let icon = make_icon();
        assert_eq!(icon.width, 256);
        assert_eq!(icon.height, 256);
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        assert_eq!(icon.rgba[3], 0, "top-left corner pixel is outside the tile");
        let pixel = |x: usize, y: usize| {
            let index = (y * 256 + x) * 4;
            &icon.rgba[index..index + 4]
        };
        // Centre of the top-right key: 71 of 108 units on both axes.
        let centre = pixel(168, 68);
        assert_eq!(&centre[..3], &[0xDA, 0xFA, 0x9C]);
        assert_eq!(centre[3], 255);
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
