//! The playback streams of one program, as `pactl list sink-inputs` lists them:
//! what a level button of a program sets. A stream is the program's when its
//! process, or the one that started it, is the program. Paused streams are not
//! playing and are left out. Recordings never appear here. Nothing is logged.

use super::captures::process_runs;
use super::{Proc, same_name};
use crate::media::volume::parse_pactl_volume;
use crate::programs::RunsAs;

/// One playing stream of the program: the sound server's index and its level, when it reads.
#[derive(Debug, Clone, PartialEq)]
pub struct SinkInput {
    pub id: u64,
    pub volume: Option<f64>,
}

/// One stream of the listing, before it is traced to a program.
#[derive(Default)]
struct Entry {
    index: Option<u64>,
    corked: bool,
    volume: Option<f64>,
    pid: Option<u32>,
    name: Option<String>,
    binary: Option<String>,
}

/// The playing streams of `runs_as` in the listing `text`. `lookup` reads a
/// process by its id; a stream that names no process is the program's only when
/// its names are the program's and the program needs no arguments.
pub fn sink_inputs_in(
    text: &str,
    lookup: &dyn Fn(u32) -> Option<Proc>,
    runs_as: &RunsAs,
) -> Vec<SinkInput> {
    let mut entries: Vec<Entry> = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Sink Input #") {
            entries.push(Entry {
                index: rest.trim().parse().ok(),
                ..Entry::default()
            });
            continue;
        }
        let Some(entry) = entries.last_mut() else {
            continue;
        };
        if let Some(value) = line.strip_prefix("\tCorked: ") {
            entry.corked = value.trim() == "yes";
        } else if let Some(value) = line.strip_prefix("\tVolume: ") {
            entry.volume = parse_pactl_volume(value);
        } else if let Some(property) = line.strip_prefix("\t\t")
            && let Some((key, value)) = property.split_once(" = ")
        {
            let value = value.trim().trim_matches('"');
            match key.trim() {
                "application.process.id" => entry.pid = value.parse().ok(),
                "application.name" => entry.name = Some(value.to_string()),
                "application.process.binary" => entry.binary = Some(value.to_string()),
                _ => {}
            }
        }
    }
    entries
        .into_iter()
        .filter(|entry| !entry.corked)
        .filter(|entry| is_program(entry, lookup, runs_as))
        .filter_map(|entry| {
            Some(SinkInput {
                id: entry.index?,
                volume: entry.volume,
            })
        })
        .collect()
}

fn is_program(entry: &Entry, lookup: &dyn Fn(u32) -> Option<Proc>, runs_as: &RunsAs) -> bool {
    match entry.pid {
        Some(pid) => process_runs(pid, lookup, runs_as),
        None => {
            runs_as.needs.is_empty()
                && [entry.name.as_deref(), entry.binary.as_deref()]
                    .into_iter()
                    .flatten()
                    .map(|name| name.rsplit('/').next().unwrap_or(name))
                    .any(|name| runs_as.names.iter().any(|known| same_name(known, name)))
        }
    }
}

/// The playing streams of the program now, as the sound server lists them. None
/// when the listing cannot be read; an empty list is no stream.
#[cfg(target_os = "linux")]
pub async fn sink_inputs(runs_as: &RunsAs) -> Option<Vec<SinkInput>> {
    let text = super::pactl(&["list", "sink-inputs"]).await?;
    let lookup = |pid| super::linux_process(pid);
    Some(sink_inputs_in(&text, &lookup, runs_as))
}

#[cfg(test)]
#[path = "sinks_tests.rs"]
mod tests;
