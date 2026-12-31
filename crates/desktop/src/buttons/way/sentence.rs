//! What a button does, as one sentence, for the sheet and the column. Pure: the
//! words are those of `sentence()`. What is
//! not answered yet is a gap, never a guess.

use deck_host::apps::{AppSpec, Does};
use deck_host::macros::KeysTo;
use deck_host::macros::MacroKind;
use deck_host::macros::registry::{WhileHeld, url_host};
use deck_host::macros::script::MAX_SCRIPT_BYTES;
use deck_host::macros::steps::{self as host, Action, Step};
use deck_host::programs::{OPENER, Program};

use super::app_pick::is_camera;
use super::few_pick;
use super::info_hero;
use super::info_page;
use super::results;
use super::sheet::Find;
use super::{OneOf, Page, Then};
use crate::buttons::choices::{self, Choice, of_form};
use crate::buttons::open_file;
use crate::macros::address::stored_address;
use crate::macros::command_line::split_line;
use crate::macros::keys_view::key_label;
use crate::macros::model::{MacroForm, url_problem};

/// One part of a sentence: plain text, a name in bold, or a gap for what is
/// not answered yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Plain(String),
    Strong(String),
    Gap,
}

/// What an app button does, in the words of its connection's page.
fn app_said(spec: &AppSpec, form: &MacroForm) -> Vec<Piece> {
    // A game's target is its number and a source's is `scene/source`: the sentence says the name.
    let target = || match spec.does {
        Does::Play => name(&form.label),
        _ if spec.target.is_empty() => Piece::Gap,
        // A channel is named by its name, which the button's label keeps; its id is not for reading.
        Does::Join => name(&form.label),
        Does::Source => name(spec.target.rsplit('/').next().unwrap_or_default()),
        Does::Scenes
            if let [first @ .., last] = spec.targets.as_slice()
                && !first.is_empty() =>
        {
            name(format!("{} or {last}", first.join(", ")))
        }
        _ => name(spec.target.clone()),
    };
    match spec.does {
        Does::Record => vec![text("When you press it, OBS starts or stops recording.")],
        Does::Live => vec![text("When you press it, OBS asks you, then goes live.")],
        Does::Replay => vec![text("When you press it, OBS saves the last minute.")],
        Does::Scenes => vec![
            text("When you press it, OBS changes to "),
            target(),
            text("."),
        ],
        Does::Source if is_camera(form) => vec![
            text("When you press it, "),
            name(&form.label),
            text(" turns on or off."),
        ],
        Does::Source => vec![
            text("When you press it, "),
            target(),
            text(" shows or hides in OBS."),
        ],
        Does::Sound => vec![
            text("When you turn it, "),
            target(),
            text(" gets louder or quieter."),
        ],
        Does::SourceMute => vec![text("When you press it, "), target(), text(" is muted.")],
        Does::MicLevel => vec![text(
            "When you turn it, Input Volume in Discord gets louder or quieter. When you press it, the mic is muted.",
        )],
        Does::SoundLevel => vec![text(
            "When you turn it, Output Volume in Discord gets louder or quieter. When you press it, the sound is turned off.",
        )],
        Does::MicDevice => vec![
            text("When you press it, Discord uses one of "),
            target(),
            text(" as the mic."),
        ],
        Does::SoundDevice => vec![
            text("When you press it, Discord uses one of "),
            target(),
            text(" for the sound."),
        ],
        Does::PushToTalk => vec![text(
            "When you press it, Discord changes between Push to Talk and Voice Activity.",
        )],
        Does::Container => vec![
            text("When you press it, "),
            target(),
            text(" starts or stops."),
        ],
        Does::Project => vec![
            text("When you press it, all of "),
            target(),
            text(" starts or stops."),
        ],
        Does::Play => vec![text("When you press it, "), target(), text(" starts.")],
        Does::Mute => vec![
            text("When you press it, your mic in Discord is "),
            name("muted or open"),
            text("."),
        ],
        Does::Deafen => vec![
            text("When you press it, you hear Discord "),
            name("or not"),
            text("."),
        ],
        Does::Join => vec![text("When you press it, you join "), target(), text(".")],
        Does::Leave => vec![
            text("When you press it, you leave the "),
            name("voice channel"),
            text("."),
        ],
        Does::Voice => vec![
            text("It shows your "),
            name("voice channel"),
            text(" in Discord."),
        ],
    }
}

fn text(words: &str) -> Piece {
    Piece::Plain(words.to_string())
}

fn name(words: impl Into<String>) -> Piece {
    Piece::Strong(words.into())
}

/// What `form` does, as a sentence, when it is a button of `choice`. A program
/// is named as the list names it, else by its file name. `only` is the program
/// a mic or a keys button works in, once the form can hold one.
pub fn sentence(
    form: &MacroForm,
    choice: Choice,
    programs: &[Program],
    only: Option<&str>,
) -> Vec<Piece> {
    if choice == Choice::Talk {
        return talk_said(form, programs, form.of.is_some());
    }
    // A form of another kind has none of this choice's answers: it reads as a gap.
    if of_form(form) != choice {
        return gapped(choice, only);
    }
    // The program a keys button or a mic is for is named from the form itself.
    let held = match choice {
        Choice::Keys => form.to.as_ref().map(|to| named_program(to, programs)),
        Choice::Mic => form.of.as_ref().map(|of| named_program(of, programs)),
        _ => None,
    };
    let only = only.or(held.as_deref());
    // A button that shows on and off says that a press turns it.
    if matches!(choice, Choice::Program | Choice::Keys | Choice::Script) && form.switch.is_some() {
        return press_words(form, programs)
            .map_or_else(|| gapped(choice, only), |words| switch_said(&words));
    }
    let said = match choice {
        Choice::Program => program_name(form, programs)
            .map(|program| vec![text("When you press it, "), name(program), text(" opens.")]),
        Choice::Folder => choices::folder_path(form).and_then(|path| {
            let folder = std::path::Path::new(&path)
                .file_name()?
                .to_string_lossy()
                .into_owned();
            Some(vec![
                text("When you press it, the folder "),
                name(folder),
                text(" opens."),
            ])
        }),
        Choice::Open => (!form.file.is_empty()).then(|| {
            let file = name(open_file::file_name(&form.file));
            let how = if form.quiet {
                " runs, and you see nothing of it."
            } else {
                " opens, like a double click."
            };
            vec![text("When you press it, "), file, text(how)]
        }),
        Choice::Website => site_of(&form.url).map(|site| {
            vec![
                text("When you press it, "),
                name(site),
                text(" opens in your browser."),
            ]
        }),
        Choice::Keys => keys_sentence(form, only),
        // A wheel of keys says the keys of each way; a volume or a level says what it changes.
        Choice::Level
            if form
                .level
                .as_ref()
                .is_some_and(|level| level.of == deck_host::macros::level::LevelOf::Keys) =>
        {
            form.level.as_ref().map(|level| {
                vec![
                    text("Turning it right presses "),
                    name(keys_words(&level.right)),
                    text(", left "),
                    name(keys_words(&level.left)),
                    text("."),
                ]
            })
        }
        Choice::Level => form.level.as_ref().map(|level| {
            let only = (level.of == deck_host::macros::level::LevelOf::Program).then(|| {
                named_program(
                    &KeysTo {
                        command: level.command.clone(),
                        args: level.args.clone(),
                    },
                    programs,
                )
            });
            super::level::said(level.of, level.how, only.as_deref())
        }),
        Choice::Few => form
            .few
            .as_ref()
            .map(|few| few_pick::sentence(&few.outputs)),
        Choice::Music => Some(vec![text("It shows what is playing, with its buttons.")]),
        Choice::Limits => Some(vec![
            text("It shows how much of your "),
            Piece::Strong(
                results::provider_name(form.limits.as_deref())
                    .unwrap_or("AI")
                    .into(),
            ),
            text(" limit is used."),
        ]),
        Choice::Timer => Some(vec![text("It sets a timer that rings on this PC.")]),
        Choice::Talk => Some(talk_said(&MacroForm::default(), &[], true)),
        Choice::Steps => Some(steps_said(&form.steps)),
        Choice::App => form.app.as_ref().map(|spec| app_said(spec, form)),
        Choice::Info => form.info.as_ref().map(|spec| {
            info_hero::said(&info_page::Pick::of_spec(spec))
                .into_iter()
                .map(|(strong, words)| {
                    if strong {
                        name(words)
                    } else {
                        Piece::Plain(words)
                    }
                })
                .collect()
        }),
        Choice::Volume => match form.chord.first().map(String::as_str) {
            Some("volume_up") if form.chord.len() == 1 => Some(vec![
                text("Each press makes it a little "),
                name("louder"),
                text("."),
            ]),
            Some("volume_down") if form.chord.len() == 1 => Some(vec![
                text("Each press makes it a little "),
                name("quieter"),
                text("."),
            ]),
            _ => None,
        },
        Choice::Script => {
            let usable = !form.script.trim().is_empty() && form.script.len() <= MAX_SCRIPT_BYTES;
            usable.then(script_said)
        }
        Choice::Screenshot
        | Choice::Lock
        | Choice::Sleep
        | Choice::Mic
        | Choice::Sound
        | Choice::PlayPause
        | Choice::Next
        | Choice::Previous => fixed(choice, only),
    };
    said.unwrap_or_else(|| gapped(choice, only))
}

/// The name of the program a keys button or a mic is for, as the program list
/// names it; by the file name of its command when the list has no such program.
pub fn named_program(to: &KeysTo, programs: &[Program]) -> String {
    if let Some((index, _)) = choices::match_program(programs, &to.command, &to.args) {
        return programs[index].name.clone();
    }
    to.command
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(&to.command)
        .to_string()
}

/// "Each press turns your mic off and on, only in ...": the mic of one program
/// before the program is chosen.
fn mic_in_gap() -> Vec<Piece> {
    vec![
        text("Each press turns your "),
        name("mic"),
        text(" off and on, only in "),
        Piece::Gap,
        text("."),
    ]
}

/// What a hold-to-talk tile does while it is held, as a sentence. `one` says that
/// it works in one program: the program's name, or a gap while none is chosen.
pub fn talk_said(form: &MacroForm, programs: &[Program], one: bool) -> Vec<Piece> {
    let muted = form.while_held == Some(WhileHeld::Muted);
    let mut pieces = vec![
        text("While you hold it, "),
        name(if muted {
            "your mic is muted"
        } else {
            "your mic is open"
        }),
    ];
    if one {
        pieces.push(text(" only in "));
        pieces.push(match form.of.as_ref() {
            Some(of) => name(named_program(of, programs)),
            None => Piece::Gap,
        });
    } else if muted {
        pieces.push(text(" everywhere"));
    } else {
        pieces.push(text(" in every program"));
    }
    pieces.push(text(if muted {
        ". It opens again when you let go."
    } else {
        ". It closes when you let go."
    }));
    pieces
}

/// What a button of several steps does, as a sentence: its first step, and how many more
/// run after it, one after another.
pub fn steps_said(steps: &[Step]) -> Vec<Piece> {
    let Some(first) = steps.first() else {
        return vec![text("When you press it, nothing happens yet.")];
    };
    let mut pieces = vec![text("When you press it, ")];
    pieces.extend(first_step_said(first));
    if steps.len() > 1 {
        let more = steps.len() - 1;
        pieces.push(text(", then "));
        pieces.push(name(format!(
            "{more} more {}",
            if more == 1 { "step" } else { "steps" }
        )));
        // One more step runs; two or more run.
        pieces.push(text(if more == 1 {
            " runs, one after another"
        } else {
            " run, one after another"
        }));
    }
    pieces.push(text("."));
    pieces
}

/// The first step as the words of its sentence, without the full stop.
fn first_step_said(step: &Step) -> Vec<Piece> {
    match &step.action {
        Action::Open { command, args } if command == OPENER => {
            let folder = args
                .first()
                .and_then(|path| std::path::Path::new(path).file_name())
                .map_or_else(
                    || "folder".to_string(),
                    |file| file.to_string_lossy().into_owned(),
                );
            vec![text("the folder "), name(folder), text(" opens")]
        }
        Action::Open { command, .. } => {
            vec![name(host::program_label(step, command)), text(" opens")]
        }
        Action::Url { url } => vec![name(url_host(url).unwrap_or("the website")), text(" opens")],
        Action::Keys { keys, to } => {
            let chord = keys
                .iter()
                .map(|key| key_label(key))
                .collect::<Vec<_>>()
                .join(" + ");
            let mut pieces = vec![text("it presses "), name(chord)];
            if let Some(to) = to {
                pieces.push(text(" in "));
                pieces.push(name(host::keys_program_label(step, to)));
            }
            pieces
        }
        Action::Volume { percent } => {
            vec![text("the volume goes to "), name(format!("{percent}%"))]
        }
        Action::Wait { seconds } => vec![
            text("it waits "),
            name(format!(
                "{seconds} {}",
                if *seconds == 1 { "second" } else { "seconds" }
            )),
        ],
        Action::Script { .. } => vec![name("your script"), text(" runs")],
    }
}

/// The sentence of a page before anything on it is answered.
pub fn unfinished(page: &Page) -> Vec<Piece> {
    match page {
        Page::Steps => steps_said(&[]),
        Page::Info(_) => vec![text("It shows "), Piece::Gap, text(".")],
        Page::App(_) | Page::Camera => vec![text("When you press it, "), Piece::Gap, text(".")],
        Page::Connection(_) | Page::Sub(_) | Page::Project(_) | Page::Workflow => {
            vec![text("It shows "), Piece::Gap, text(".")]
        }
        Page::ProgramOf(OneOf::Mic) => mic_in_gap(),
        Page::ProgramOf(OneOf::Talk) => talk_said(&MacroForm::default(), &[], true),
        Page::ProgramOf(OneOf::Keys) => vec![
            text("When you press it, "),
            Piece::Gap,
            text(" gets "),
            Piece::Gap,
            text("."),
        ],
        Page::What => vec![text("When you press it, "), Piece::Gap],
        Page::Open => vec![text("When you press it, "), Piece::Gap, text(" opens.")],
        Page::Keys {
            then: Some(Then::Wheel),
            ..
        } => vec![
            text("Turning it right presses "),
            Piece::Gap,
            text(", left "),
            Piece::Gap,
            text("."),
        ],
        Page::Keys { only: None, .. } => {
            vec![text("When you press it, your PC presses "), Piece::Gap]
        }
        Page::Keys { only, .. } => {
            gapped(Choice::Keys, only.as_ref().map(|only| only.name.as_str()))
        }
        Page::Sound | Page::Mic | Page::Media => vec![text("When you press it, "), Piece::Gap],
        Page::Speaker(_) => vec![text("When you use it, "), Piece::Gap],
        Page::Pc => vec![text("When you press it, your PC "), Piece::Gap],
        // The watch and the script for off are of a made button, which says itself.
        Page::Teach | Page::OffScript => switch_unnamed(),
        Page::Script => gapped(Choice::Script, None),
        Page::WheelLeft(right) => vec![
            text("Turning it right presses "),
            name(keys_words(right)),
            text(", left "),
            Piece::Gap,
            text("."),
        ],
        Page::Path(kind) => gapped(
            match kind {
                Find::Program => Choice::Program,
                Find::Folder => Choice::Folder,
                Find::File => Choice::Program,
                Find::Script => Choice::Script,
            },
            None,
        ),
        // The last pages show the made button's own sentence, never this one.
        Page::Last | Page::Pictures => vec![text("When you press it, "), Piece::Gap],
        Page::Use(pick) => super::level::unchosen(pick),
        Page::Limits { .. } => vec![
            text("It shows how much of your "),
            Piece::Gap,
            text(" limit is used."),
        ],
        Page::VolumeOf => vec![
            text("It changes the "),
            Piece::Strong("volume".into()),
            text(" of "),
            Piece::Gap,
            text("."),
        ],
    }
}

/// The text of a sentence for screen readers: a gap reads "something".
pub fn plain(pieces: &[Piece]) -> String {
    pieces
        .iter()
        .map(|piece| match piece {
            Piece::Plain(words) | Piece::Strong(words) => words.as_str(),
            Piece::Gap => "something",
        })
        .collect()
}

/// The address of a website as it reads: without `https://`, `http://` and `www.`.
pub fn address_text(url: &str) -> String {
    let stored = url.trim();
    let lower = stored.to_ascii_lowercase();
    let without_scheme = ["https://", "http://"]
        .iter()
        .find_map(|scheme| lower.starts_with(scheme).then(|| &stored[scheme.len()..]))
        .unwrap_or(stored);
    let without_www = match without_scheme.get(..4) {
        Some(start) if start.eq_ignore_ascii_case("www.") => &without_scheme[4..],
        _ => without_scheme,
    };
    without_www.to_string()
}

/// The address a website button of `url` opens as it reads, when it is one the
/// host accepts.
fn site_of(url: &str) -> Option<String> {
    let stored = stored_address(url);
    url_problem(&stored)
        .is_none()
        .then(|| address_text(&stored))
}

/// The name of the program a button starts: the one of the list it is, else its file name.
fn program_name(form: &MacroForm, programs: &[Program]) -> Option<String> {
    let words = split_line(&form.program).ok()?;
    let (command, args) = words.split_first()?;
    if command.is_empty() {
        return None;
    }
    if let Some((index, _)) = choices::match_program(programs, command, args) {
        return Some(programs[index].name.clone());
    }
    let file = command.rsplit(['/', '\\']).next().unwrap_or(command);
    (!file.is_empty()).then(|| file.to_string())
}

/// What a switch's press is, as its sentence names it: the keys, the program, or
/// "your script". None while the press is not chosen.
fn press_words(form: &MacroForm, programs: &[Program]) -> Option<String> {
    match form.kind {
        MacroKind::Hotkey => (!form.chord.is_empty()).then(|| keys_words(&form.chord)),
        MacroKind::Command => program_name(form, programs),
        MacroKind::Script => (!form.script.trim().is_empty()).then(|| "your script".to_string()),
        _ => None,
    }
}

/// "Each press turns it on or off, with `words`." The press is what the switch is turned with.
fn switch_said(words: &str) -> Vec<Piece> {
    vec![
        text("Each press turns it "),
        name("on or off"),
        text(", with "),
        name(words),
        text("."),
    ]
}

/// The sentence of a script button whose script is typed: "your script runs."
pub fn script_said() -> Vec<Piece> {
    vec![
        text("When you press it, "),
        name("your script"),
        text(" runs."),
    ]
}

/// "Each press turns it on or off." before the press is known.
fn switch_unnamed() -> Vec<Piece> {
    vec![text("Each press turns it "), name("on or off"), text(".")]
}

/// The keys as they read in a sentence: "Ctrl + C".
fn keys_words(chord: &[String]) -> String {
    chord
        .iter()
        .map(|key| key_label(key))
        .collect::<Vec<_>>()
        .join(" + ")
}

/// The keys the keys page has recorded, named in its sentence: "When you press
/// it, your PC presses Ctrl + C.", or with the program the keys go to.
pub fn recorded_keys(chord: &[String], only: Option<&str>) -> Vec<Piece> {
    let keys = keys_words(chord);
    match only {
        Some(only) => vec![
            text("When you press it, "),
            name(only),
            text(" gets "),
            name(keys),
            text("."),
        ],
        None => vec![
            text("When you press it, your PC presses "),
            name(keys),
            text("."),
        ],
    }
}

fn keys_sentence(form: &MacroForm, only: Option<&str>) -> Option<Vec<Piece>> {
    if form.chord.is_empty() {
        return None;
    }
    let keys = keys_words(&form.chord);
    Some(if form.hold {
        let mut pieces = vec![text("Your PC holds "), name(keys)];
        if let Some(only) = only {
            pieces.extend([text(" in "), name(only)]);
        }
        pieces.push(text(" for as long as you keep the button down."));
        pieces
    } else if let Some(only) = only {
        vec![
            text("When you press it, "),
            name(only),
            text(" gets "),
            name(keys),
            text("."),
        ]
    } else {
        vec![
            text("When you press it, your PC presses "),
            name(keys),
            text("."),
        ]
    })
}

/// The sentence of a choice whose words need no answer, `only` in its one program if given.
fn fixed(choice: Choice, only: Option<&str>) -> Option<Vec<Piece>> {
    let pieces = match choice {
        Choice::Mic => {
            let mut pieces = vec![
                text("Each press turns your "),
                name("mic"),
                text(" off and on"),
            ];
            if let Some(only) = only {
                pieces.extend([text(", only in "), name(only)]);
            }
            pieces.push(text("."));
            pieces
        }
        Choice::Sound => vec![
            text("Each press turns the "),
            name("sound"),
            text(" off and on."),
        ],
        Choice::Lock => vec![
            text("When you press it, your PC "),
            name("locks"),
            text("."),
        ],
        Choice::Sleep => vec![
            text("When you press it, your PC goes to "),
            name("sleep"),
            text("."),
        ],
        Choice::Screenshot => vec![
            text("When you press it, your PC takes a "),
            name("screenshot"),
            text("."),
        ],
        Choice::PlayPause => vec![
            text("Each press "),
            name("plays or pauses"),
            text(" your music or video."),
        ],
        Choice::Next => vec![
            text("When you press it, the "),
            name("next song"),
            text(" plays."),
        ],
        Choice::Previous => {
            vec![
                text("When you press it, the "),
                name("previous song"),
                text(" plays."),
            ]
        }
        _ => return None,
    };
    Some(pieces)
}

/// The sentence of `choice` with a gap for each answer that is not there yet.
fn gapped(choice: Choice, only: Option<&str>) -> Vec<Piece> {
    match choice {
        Choice::Program | Choice::Open => {
            vec![text("When you press it, "), Piece::Gap, text(" opens.")]
        }
        Choice::Folder => vec![
            text("When you press it, the folder "),
            Piece::Gap,
            text(" opens."),
        ],
        Choice::Website => {
            vec![
                text("When you press it, "),
                Piece::Gap,
                text(" opens in your browser."),
            ]
        }
        Choice::Keys => match only {
            Some(only) => vec![
                text("When you press it, "),
                name(only),
                text(" gets "),
                Piece::Gap,
                text("."),
            ],
            None => vec![
                text("When you press it, your PC presses "),
                Piece::Gap,
                text("."),
            ],
        },
        Choice::Volume => vec![text("Each press makes it a little "), Piece::Gap, text(".")],
        Choice::Script => vec![text("When you press it, "), Piece::Gap, text(" runs.")],
        _ => fixed(choice, only).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests;
