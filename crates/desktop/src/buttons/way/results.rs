//! The results of the search, made from fixed tables: the websites
//! used a lot, the things of the sound and the PC, the common keys, and the
//! form or page each result leads to. Pure; `find` decides which are shown.

use std::path::Path;

use super::few_pick;
use super::find::{Found, Lead, PersonFolder, Picture};
use super::level;
use super::parts;
use super::{Only, Page, Then};
use crate::buttons::choices::{self, Choice, Filled};
use crate::buttons::edit_save;
use crate::buttons::model::UNGROUPED_PAGE;
use crate::macros::address::stored_address;
use crate::macros::colour::SWATCHES;
use crate::macros::keys_view::key_label;
use crate::macros::model::MacroForm;
use deck_host::macros::KeysTo;
use deck_host::macros::info::Shows;
use deck_host::macros::level::LevelOf;
use deck_host::programs::Program;

pub(super) const CORAL: &str = SWATCHES[0];
pub(super) const AMBER: &str = SWATCHES[1];
pub(super) const GREEN: &str = SWATCHES[2];
pub(super) const CYAN: &str = SWATCHES[3];
pub(super) const BLUE: &str = SWATCHES[4];
pub(super) const VIOLET: &str = SWATCHES[5];
pub(super) const SLATE: &str = SWATCHES[6];

/// The most results shown. The first is the one Enter takes.
pub(super) const SHOWN: usize = 9;
pub(super) const FOLDER_WORDS: &str = "folder files";
pub(super) const FILES_TITLE: &str = "Files and scripts";
pub(super) const FILES_WORDS: &str = "script bat shortcut file document powershell python";
pub(super) const KEY_WORDS: &str = "shortcut keys keyboard";

/// A website used a lot: its name, address, picture, colour and the words it is found by.
pub(super) struct Site {
    pub(super) name: &'static str,
    pub(super) address: &'static str,
    pub(super) picture: &'static str,
    pub(super) colour: &'static str,
    pub(super) words: &'static str,
}

pub(super) const SITES: [Site; 6] = [
    Site {
        name: "YouTube",
        address: "youtube.com",
        picture: "youtube-logo",
        colour: CORAL,
        words: "video",
    },
    Site {
        name: "Twitch",
        address: "twitch.tv",
        picture: "twitch-logo",
        colour: VIOLET,
        words: "stream",
    },
    Site {
        name: "GitHub",
        address: "github.com",
        picture: "github-logo",
        colour: SLATE,
        words: "code",
    },
    Site {
        name: "WhatsApp",
        address: "web.whatsapp.com",
        picture: "whatsapp-logo",
        colour: GREEN,
        words: "chat message",
    },
    Site {
        name: "Telegram",
        address: "web.telegram.org",
        picture: "telegram-logo",
        colour: CYAN,
        words: "chat message",
    },
    Site {
        name: "ChatGPT",
        address: "chatgpt.com",
        picture: "open-ai-logo",
        colour: SLATE,
        words: "ai",
    },
];

/// The keys a common shortcut presses, under the name it is found by.
pub(super) const COMMON_KEYS: [(&str, [&str; 2]); 6] = [
    ("Copy", ["ctrl", "c"]),
    ("Paste", ["ctrl", "v"]),
    ("Undo", ["ctrl", "z"]),
    ("Save", ["ctrl", "s"]),
    ("Switch window", ["alt", "tab"]),
    ("Close window", ["alt", "f4"]),
];

/// What a sound, PC or music result makes a button do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Make {
    Choice(Choice),
    /// The timer tile: made as "This is your tile", where only its name is asked.
    Timer,
    /// The volume-down key: the volume choice, set to quieter rather than louder.
    Quieter,
    /// The hold-to-talk tile that mutes the mic while held.
    HoldMuted,
    /// A level: its page asks how it is used (a volume of one program asks its program first).
    Level(LevelOf),
    /// One of a few of the PC's outputs: made at once from the outputs the PC lists.
    Few,
    /// The AI limits tile: its provider is asked first, on "Which one?", when there is more than one.
    Limits,
    /// An info tile: "Show something" with no kind chosen, or a ready-made one with its kind chosen on its page.
    Info(Option<Shows>),
}

/// The command a program is found by, as a keys button or a mic for it names it.
pub(super) fn to_of(program: &Program) -> KeysTo {
    KeysTo {
        command: program.command.clone(),
        args: program.args.clone(),
    }
}

/// A result that is a choice of the table in `choices`, with its own tile words.
pub(super) struct Thing {
    pub(super) title: &'static str,
    pub(super) line: &'static str,
    pub(super) words: &'static str,
    pub(super) picture: &'static str,
    pub(super) colour: &'static str,
    pub(super) make: Make,
}

pub(super) static THINGS: [Thing; 27] = [
    Thing {
        title: "Mute my mic",
        line: "The button shows if it is on",
        words: "microphone mute quiet voice one program only call game",
        picture: "microphone",
        colour: GREEN,
        make: Make::Choice(Choice::Mic),
    },
    Thing {
        title: "Mute the sound",
        line: "The button shows if it is on",
        words: "speaker mute silent quiet audio",
        picture: "speaker-high",
        colour: BLUE,
        make: Make::Choice(Choice::Sound),
    },
    Thing {
        title: "Several steps",
        line: "One press, one thing after another",
        words: "steps several routine one after another list",
        picture: "list-numbers",
        colour: BLUE,
        make: Make::Choice(Choice::Steps),
    },
    Thing {
        title: choices::TALK_NAME,
        line: "Open only while you hold it",
        words: "hold to talk push to talk talk mute while cough",
        picture: "microphone",
        colour: GREEN,
        make: Make::Choice(Choice::Talk),
    },
    Thing {
        title: choices::TALK_MUTE_NAME,
        line: "Muted only while you hold it",
        words: "hold to mute talk cough mute while",
        picture: "microphone",
        colour: GREEN,
        make: Make::HoldMuted,
    },
    Thing {
        title: "Play and pause",
        line: "Music and videos",
        words: "music song video stop media one key",
        picture: "play",
        colour: CYAN,
        make: Make::Choice(Choice::PlayPause),
    },
    Thing {
        title: "Next song",
        line: "Music and videos",
        words: "music skip forward media one key",
        picture: "skip-forward",
        colour: CYAN,
        make: Make::Choice(Choice::Next),
    },
    Thing {
        title: "Previous song",
        line: "Music and videos",
        words: "music back media one key",
        picture: "skip-back",
        colour: CYAN,
        make: Make::Choice(Choice::Previous),
    },
    Thing {
        title: "Louder",
        line: "Music and videos",
        words: "volume up sound",
        picture: "speaker-high",
        colour: CYAN,
        make: Make::Choice(Choice::Volume),
    },
    Thing {
        title: "Quieter",
        line: "Music and videos",
        words: "volume down sound",
        picture: "speaker-high",
        colour: CYAN,
        make: Make::Quieter,
    },
    Thing {
        title: "Lock it",
        line: "Your password unlocks it",
        words: "lock screen away password",
        picture: "lock-simple",
        colour: SLATE,
        make: Make::Choice(Choice::Lock),
    },
    Thing {
        title: "Put it to sleep",
        line: "Your phone asks first",
        words: "sleep standby night",
        picture: "moon",
        colour: VIOLET,
        make: Make::Choice(Choice::Sleep),
    },
    Thing {
        title: "Take a screenshot",
        line: "A picture of your screen",
        words: "print screen picture capture",
        picture: "monitor-play",
        colour: CYAN,
        make: Make::Choice(Choice::Screenshot),
    },
    Thing {
        title: "Volume of the PC",
        line: "As a wheel, a slider or two buttons",
        words: "volume loud louder quiet quieter sound wheel knob slider",
        picture: "speaker-high",
        colour: CYAN,
        make: Make::Level(LevelOf::Pc),
    },
    Thing {
        title: "Volume of one program",
        line: level::tile_line(LevelOf::Program),
        words: "volume mixer game music chat wheel slider",
        picture: "faders",
        colour: VIOLET,
        make: Make::Level(LevelOf::Program),
    },
    Thing {
        title: "How loud my mic is",
        line: "As a wheel or a slider",
        words: "microphone level gain volume",
        picture: "microphone",
        colour: GREEN,
        make: Make::Level(LevelOf::Mic),
    },
    Thing {
        title: "Brightness of the screen",
        line: "As a slider or a wheel",
        words: "screen light dim bright brighter darker monitor",
        picture: "lightbulb",
        colour: AMBER,
        make: Make::Level(LevelOf::Light),
    },
    Thing {
        title: few_pick::TILE,
        line: few_pick::TILE_LINE,
        words: "speakers headset headphones output device switch",
        picture: few_pick::PICTURE,
        colour: BLUE,
        make: Make::Few,
    },
    Thing {
        title: MUSIC_TITLE,
        line: "What is playing, with its buttons",
        words: "music song cover player video stop media",
        picture: "music-notes",
        colour: CYAN,
        make: Make::Choice(Choice::Music),
    },
    Thing {
        title: LIMITS_TITLE,
        line: "How much of your limit is used",
        words: "limit usage claude tokens opencode codex antigravity",
        picture: "gauge",
        colour: VIOLET,
        make: Make::Limits,
    },
    Thing {
        title: TIMER_TITLE,
        line: "Runs and rings on this PC",
        words: "timer tea alarm countdown minutes",
        picture: "timer",
        colour: VIOLET,
        make: Make::Timer,
    },
    Thing {
        title: INFO_TITLE,
        line: "A number or a short text, always up to date",
        words: "info show something number text value always up to date",
        picture: "gauge",
        colour: BLUE,
        make: Make::Info(None),
    },
    Thing {
        title: "Disk",
        line: "How full it is",
        words: "disk space storage full drive hard",
        picture: "hard-drive",
        colour: BLUE,
        make: Make::Info(Some(Shows::Disk)),
    },
    Thing {
        title: "AI limit",
        line: "How much is used",
        words: "ai limit claude tokens used opencode codex antigravity",
        picture: "sparkle",
        colour: VIOLET,
        make: Make::Info(Some(Shows::Limit)),
    },
    Thing {
        title: "Days until",
        line: "A date you choose",
        words: "days until countdown date birthday",
        picture: "clock-countdown",
        colour: BLUE,
        make: Make::Info(Some(Shows::Days)),
    },
    Thing {
        title: "Time in a city",
        line: "Any city",
        words: "time city world zone tokyo",
        picture: "globe-hemisphere-east",
        colour: BLUE,
        make: Make::Info(Some(Shows::City)),
    },
    Thing {
        title: "Your own script",
        line: "The last line it prints",
        words: "own output last line printed",
        picture: "file-code",
        colour: BLUE,
        make: Make::Info(Some(Shows::Script)),
    },
];

/// The tile of the Music tile on "Music and videos", and of the AI limits on "Control this PC".
pub(super) const MUSIC_TITLE: &str = "Music on your deck";
pub(super) const LIMITS_TITLE: &str = "AI limits";
/// The title of the timer tile's card on "Control this PC".
pub(super) const TIMER_TITLE: &str = "Timer";
/// The title of the info tile's card on "Control this PC".
pub(super) const INFO_TITLE: &str = "Show something";
/// The line of "Music on your deck" when the open deck has one already.
pub(super) const ALREADY_LINE: &str = "Already on this deck";

/// The providers an AI limits tile can show, with the name and the words they are told by,
/// in the order of "Which one?".
pub(crate) const PROVIDERS: [(&str, &str, &str, &str); 4] = [
    ("claude", "Claude", "asterisk", CORAL),
    ("opencode", "OpenCode Go", "code", CYAN),
    ("codex", "Codex", "brain", GREEN),
    ("antigravity", "Antigravity", "planet", VIOLET),
];

pub(super) fn program_found(index: usize, program: &Program) -> Found {
    let (mut form, from) = blank();
    choices::take_program(&mut form, &from, program);
    let now = choices::filled(Choice::Program, &form, Some(program));
    look(&mut form, &now.name, now.picture, now.colour);
    Found {
        picture: Picture::Program(index),
        colour: now.colour,
        title: format!("Open {}", now.name),
        line: "Program".into(),
        lead: Lead::Form(Box::new(form)),
        inside: None,
    }
}

pub(super) fn site_found(site: &Site) -> Found {
    let mut form = blank_form(Choice::Website);
    form.url = stored_address(site.address);
    look(&mut form, site.name, site.picture, site.colour);
    Found {
        picture: Picture::Symbol(site.picture),
        colour: site.colour,
        title: format!("Open {}", site.name),
        line: site.address.into(),
        lead: Lead::Form(Box::new(form)),
        inside: None,
    }
}

pub(super) fn folder_found(folder: &PersonFolder, name: &str) -> Found {
    let (mut form, from) = blank();
    choices::set_path(&mut form, &from, &folder.path.to_string_lossy());
    look(&mut form, name, folder.icon, folder.colour);
    Found {
        picture: Picture::Symbol(folder.icon),
        colour: folder.colour,
        title: format!("Open {name}"),
        line: "Folder".into(),
        lead: Lead::Form(Box::new(form)),
        inside: None,
    }
}

pub(super) fn thing_found(thing: &Thing) -> Found {
    let (mut form, from) = blank();
    let choice = match thing.make {
        Make::Choice(choice) => {
            choices::change(&mut form, &from, choice);
            choice
        }
        Make::Quieter => {
            choices::set_louder(&mut form, &from, false);
            Choice::Volume
        }
        Make::HoldMuted => {
            return Found {
                picture: Picture::Symbol(thing.picture),
                colour: thing.colour,
                title: thing.title.into(),
                line: thing.line.into(),
                lead: Lead::Form(Box::new(hold_form(true))),
                inside: None,
            };
        }
        // The outputs are the ones the PC lists now: the button starts with the connected ones.
        Make::Few => {
            let listed = super::reach::outputs().unwrap_or_default();
            let outputs = few_pick::first(&listed);
            return Found {
                picture: Picture::Symbol(thing.picture),
                colour: thing.colour,
                title: thing.title.into(),
                line: thing.line.into(),
                lead: Lead::Form(Box::new(few_form(outputs))),
                inside: None,
            };
        }
        Make::Timer => {
            return Found {
                picture: Picture::Symbol(thing.picture),
                colour: thing.colour,
                title: thing.title.into(),
                line: thing.line.into(),
                lead: Lead::Form(Box::new(timer_form())),
                inside: None,
            };
        }
        // The one number of an AI limit is asked on the page of the limits.
        Make::Info(Some(Shows::Limit)) => {
            return Found {
                picture: Picture::Symbol(thing.picture),
                colour: thing.colour,
                title: thing.title.into(),
                line: thing.line.into(),
                lead: Lead::Page(Page::Limits { one: true }),
                inside: None,
            };
        }
        // The info tile's page asks what it shows; a ready-made one has its kind chosen there.
        Make::Info(kind) => {
            return Found {
                picture: Picture::Symbol(thing.picture),
                colour: thing.colour,
                title: thing.title.into(),
                line: thing.line.into(),
                lead: Lead::Page(Page::Info(kind)),
                inside: None,
            };
        }
        // The page asks the provider and how much of it.
        Make::Limits => {
            return Found {
                picture: Picture::Symbol(thing.picture),
                colour: thing.colour,
                title: thing.title.into(),
                line: thing.line.into(),
                lead: Lead::Page(Page::Limits { one: false }),
                inside: None,
            };
        }
        // A level's page asks how it is used; a volume of one program asks its program first.
        Make::Level(LevelOf::Program) => {
            return Found {
                picture: Picture::Symbol(thing.picture),
                colour: thing.colour,
                title: thing.title.into(),
                line: thing.line.into(),
                lead: Lead::Page(Page::VolumeOf),
                inside: None,
            };
        }
        Make::Level(of) => {
            return Found {
                picture: Picture::Symbol(thing.picture),
                colour: thing.colour,
                title: thing.title.into(),
                line: thing.line.into(),
                lead: Lead::Page(Page::Use(level::kind_pick(of))),
                inside: None,
            };
        }
    };
    let now = choices::filled(choice, &form, None);
    // A talk tile's look is the one its mute setting gives (`choices::talk_look`), not the card's.
    if choice == Choice::Talk {
        look(&mut form, &now.name, now.picture, now.colour);
    } else {
        look(&mut form, &now.name, thing.picture, thing.colour);
    }
    Found {
        picture: Picture::Symbol(thing.picture),
        colour: thing.colour,
        title: thing.title.into(),
        line: thing.line.into(),
        lead: Lead::Form(Box::new(form)),
        inside: None,
    }
}

/// The thing of the table called `title`.
pub(super) fn thing(title: &str) -> &'static Thing {
    THINGS
        .iter()
        .find(|thing| thing.title == title)
        .expect("a thing of the table")
}

/// A new hold-to-talk tile; `muted` mutes the mic while held.
pub(super) fn hold_form(muted: bool) -> MacroForm {
    let mut form = thing_form(choices::TALK_NAME);
    super::talk::set_muted(&mut form, muted);
    form
}

/// A button of one of a few with `outputs`, named and pictured as a new one is.
pub(super) fn few_form(outputs: Vec<deck_host::macros::few::FewOutput>) -> MacroForm {
    let (mut form, from) = blank();
    choices::change(&mut form, &from, Choice::Few);
    form.few = Some(deck_host::macros::few::FewSpec { outputs });
    look(&mut form, few_pick::NAME, few_pick::PICTURE, BLUE);
    form
}

/// The name of a provider whose limits a tile shows, by its id; None for any other.
pub(crate) fn provider_name(id: Option<&str>) -> Option<&'static str> {
    let id = id?;
    PROVIDERS
        .iter()
        .find(|(provider, ..)| *provider == id)
        .map(|(_, name, ..)| *name)
}

/// A button of the AI limits tile that shows the provider `id`, named as the tile is.
pub(super) fn limits_form(id: &str) -> MacroForm {
    let (mut form, from) = blank();
    choices::change(&mut form, &from, Choice::Limits);
    form.limits = Some(id.to_string());
    let name = PROVIDERS
        .iter()
        .find(|(provider, ..)| *provider == id)
        .map_or(LIMITS_TITLE, |(_, name, ..)| *name);
    look(&mut form, &format!("{name} limits"), "gauge", VIOLET);
    form
}

/// A new timer tile: "Timer" as its name, the violet of the timer and its picture.
pub(super) fn timer_form() -> MacroForm {
    let (mut form, from) = blank();
    choices::change(&mut form, &from, Choice::Timer);
    look(&mut form, "Timer", "timer", VIOLET);
    form
}

/// "Volume of ..." for a program found by its name: its level, as the way makes it.
pub(super) fn volume_of_found(index: usize, program: &Program, list: &[Program]) -> Found {
    let (target, inside) = level::stands_for(program, list);
    Found {
        picture: Picture::Program(index),
        colour: CYAN,
        title: format!("Volume of {}", program.name),
        line: "Louder or quieter than the rest".into(),
        lead: Lead::Page(Page::Use(level::program_pick(&target))),
        inside,
    }
}

/// The form that the search's thing `title` makes, as its tile makes it.
pub(super) fn thing_form(title: &str) -> MacroForm {
    match thing_found(thing(title)).lead {
        Lead::Form(form) => *form,
        Lead::Page(_) | Lead::Connections | Lead::Files => {
            unreachable!("a thing that is not made by its tile has no form")
        }
    }
}

pub(super) fn key_found(name: &str, chord: &[&str]) -> Found {
    let (mut form, from) = blank();
    choices::change(&mut form, &from, Choice::Keys);
    form.chord = chord.iter().map(|key| key.to_string()).collect();
    look(&mut form, name, "keyboard", BLUE);
    Found {
        picture: Picture::Symbol("keyboard"),
        colour: BLUE,
        title: name.into(),
        line: chord
            .iter()
            .map(|key| key_label(key))
            .collect::<Vec<_>>()
            .join(" + "),
        lead: Lead::Form(Box::new(form)),
        inside: None,
    }
}

pub(super) fn page_found(title: &str, line: &str, page: Page) -> Found {
    let (picture, colour) = match page {
        Page::Script => ("file-code", SLATE),
        Page::Keys {
            then: Some(Then::OnOff),
            ..
        } => ("lightning", AMBER),
        Page::Keys {
            then: Some(Then::Wheel),
            ..
        } => ("faders", BLUE),
        _ => ("keyboard", BLUE),
    };
    Found {
        picture: Picture::Symbol(picture),
        colour,
        title: title.into(),
        line: line.into(),
        lead: Lead::Page(page),
        inside: None,
    }
}

/// The tab for a file or a script, found by the words for one.
pub(super) fn files_found() -> Found {
    Found {
        picture: Picture::Symbol("file-code"),
        colour: SLATE,
        title: FILES_TITLE.into(),
        line: "Choose one, or write a script".into(),
        lead: Lead::Files,
        inside: None,
    }
}

/// "Press keys in ...": the keys page, which carries the program the keys go to.
pub(super) fn keys_in_found(program: &Program) -> Found {
    Found {
        picture: Picture::Symbol("keyboard"),
        colour: BLUE,
        title: format!("Press keys in {}", program.name),
        line: parts::EXPERIMENTAL.into(),
        lead: Lead::Page(Page::Keys {
            only: Some(Only {
                name: program.name.clone(),
                to: to_of(program),
            }),
            then: None,
        }),
        inside: None,
    }
}

/// "Mute my mic in ...": the mic of one program, made as a button of its own.
pub(super) fn mic_in_found(program: &Program, list: &[Program]) -> Found {
    let (target, inside) = level::stands_for(program, list);
    let (mut form, from) = blank();
    choices::change(&mut form, &from, Choice::Mic);
    form.of = Some(to_of(&target));
    look(
        &mut form,
        &format!("{} mic", target.name),
        "microphone",
        GREEN,
    );
    Found {
        picture: Picture::Symbol("microphone"),
        colour: GREEN,
        title: format!("Mute my mic in {}", program.name),
        line: parts::EXPERIMENTAL.into(),
        lead: Lead::Form(Box::new(form)),
        inside,
    }
}

/// A new button as the way starts it: the same fields as a new button, and what
/// the app fills in for a choice that is not made yet.
pub(super) fn blank() -> (MacroForm, Filled) {
    let form = edit_save::new_form(UNGROUPED_PAGE);
    let from = choices::filled(choices::of_form(&form), &form, None);
    (form, from)
}

/// A form of `choice` with its own kind and fields, for the search's websites.
pub(crate) fn blank_form(choice: Choice) -> MacroForm {
    let (mut form, from) = blank();
    choices::change(&mut form, &from, choice);
    form
}

/// Gives a form the name, picture and colour a result shows.
pub(crate) fn look(form: &mut MacroForm, name: &str, picture: &str, colour: &str) {
    form.label = name.to_string();
    form.icon = format!(":{picture}");
    form.colour = colour.to_string();
}

pub(super) fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buttons::choices;

    /// The media keys read their pictures from the choice table, which is where the
    /// app's own picture of each key is written.
    #[test]
    fn the_media_keys_have_the_pictures_of_their_choices() {
        for choice in [Choice::PlayPause, Choice::Next, Choice::Previous] {
            let thing = THINGS
                .iter()
                .find(|thing| thing.make == Make::Choice(choice))
                .expect("a result for the key");
            assert_eq!(thing.picture, choices::info(choice).picture, "{choice:?}");
        }
    }

    /// The table of the sound and the PC names every one of its things once.
    #[test]
    fn every_thing_of_the_table_has_its_own_title() {
        let mut titles: Vec<&str> = THINGS.iter().map(|thing| thing.title).collect();
        titles.sort_unstable();
        titles.dedup();
        assert_eq!(titles.len(), THINGS.len());
    }
}
