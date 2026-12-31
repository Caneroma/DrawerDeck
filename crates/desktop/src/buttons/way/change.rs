//! "Change" on a stored button: the sheet opens at the page of the button's kind,
//! with what it does now marked "Now", and a choice changes the button at once.
//! This file holds the rules, and nothing else: which page a kind is changed on,
//! what a choice keeps of the button as it was (the name, picture and colour the
//! person set, and the options that still make sense), which result is the one
//! the button has now. The sheet and the store are the caller's.

use deck_host::apps::AppName;
use deck_host::macros::KeysTo;
use deck_host::macros::info::Shows;
use deck_host::macros::level::LevelOf;
use deck_host::macros::registry::MacroKind;
use deck_host::macros::switch::When;

use crate::macros::command_line::split_line;

use super::connection;
use super::few_pick;
use super::find::{Found, Lead};
use super::level;
use super::{Page, Tab};
use crate::buttons::choices::{self, Choice, Filled};
use crate::buttons::model::Item;
use crate::macros::address::stored_address;
use crate::macros::model::MacroForm;

/// A stored button that Change works on: the item, and its choice and form as
/// they are now. Nothing of it is changed until the sheet takes a choice.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub item: Item,
    pub choice: Choice,
    pub form: MacroForm,
}

/// The page a choice is changed on, and the tab of "What should it open?" that
/// shows it. Each page starts with what the button has now.
pub fn page_of(choice: Choice) -> (Page, Option<Tab>) {
    match choice {
        Choice::Program => (Page::Open, Some(Tab::Programs)),
        Choice::Website => (Page::Open, Some(Tab::Websites)),
        Choice::Folder | Choice::Open => (Page::Open, Some(Tab::Files)),
        Choice::Keys => (
            Page::Keys {
                only: None,
                then: None,
            },
            None,
        ),
        Choice::Screenshot | Choice::Lock | Choice::Sleep => (Page::Pc, None),
        // The hold-to-talk tile is a mic button: its two answers are on the mic's page.
        Choice::Mic | Choice::Talk => (Page::Mic, None),
        Choice::Sound | Choice::Volume => (Page::Speaker(None), None),
        Choice::PlayPause | Choice::Next | Choice::Previous | Choice::Music => (Page::Media, None),
        Choice::Script => (Page::Script, None),
        // A volume is changed on the sound's page, a mic's level on the mic's; a brightness on
        // "Control this PC" (`page_of_change`).
        Choice::Level => (Page::Speaker(None), None),
        // The outputs are one of the answers of "What is it for?".
        Choice::Few => (Page::Sound, None),
        Choice::Limits => (Page::Limits { one: false }, None),
        // An info tile is made and changed on its page, where its kind and answers are.
        Choice::Info => (Page::Info(None), None),
        // The timer is set up on "Control this PC", where its card is; its name is changed in its column.
        Choice::Timer => (Page::Pc, None),
        // A button of several steps is changed on its list.
        Choice::Steps => (Page::Steps, None),
        // An app button is changed on its connection's page (`page_of_change`), where its action is.
        Choice::App => (Page::What, None),
    }
}

/// The page a stored button is changed on: `page_of`, and for a brightness the
/// page of "Control this PC" where its card is.
pub fn page_of_change(change: &Change) -> (Page, Option<Tab>) {
    match change.form.level.as_ref() {
        Some(level) if change.choice == Choice::Level && level.of == LevelOf::Light => {
            (Page::Pc, None)
        }
        // A wheel of keys is changed where its keys are: first right, then left.
        Some(level) if change.choice == Choice::Level && level.of == LevelOf::Keys => {
            page_of(Choice::Keys)
        }
        Some(level) if change.choice == Choice::Level && level.of == LevelOf::Mic => {
            (Page::Mic, None)
        }
        Some(level) if change.choice == Choice::Level && level.of == LevelOf::Program => {
            let pick = level::Pick {
                of: LevelOf::Program,
                only: Some(KeysTo {
                    command: level.command.clone(),
                    args: level.args.clone(),
                }),
                name: change.form.label.clone(),
                picture: "speaker-high",
                colour: super::results::CYAN,
            };
            (Page::Speaker(Some(pick)), None)
        }
        // A stored tile of a connection is changed on that connection's page, with its card marked.
        // An app button is changed on the page of its program's connection; Docker's is its list.
        _ if change.choice == Choice::App => match change.form.app.as_ref() {
            Some(spec) if spec.app == AppName::Docker => (Page::App(spec.does), None),
            Some(spec) => (
                Page::Connection(connection::Connection::of_app(spec.app)),
                None,
            ),
            None => page_of(Choice::App),
        },
        _ if change.choice == Choice::Info => match change.form.info.as_ref() {
            Some(spec) if spec.shows == Shows::Limit => (Page::Limits { one: true }, None),
            spec => match spec.and_then(connection::of_change) {
                Some(connection) => (Page::Connection(connection), None),
                None => page_of(Choice::Info),
            },
        },
        _ => page_of(change.choice),
    }
}

fn opens_same(one: &MacroForm, other: &MacroForm) -> bool {
    let target = |form: &MacroForm| {
        let definition = form.to_definition(&[]);
        (
            definition.kind,
            definition.command,
            definition.args,
            definition.file,
            definition.url,
        )
    };
    target(one) == target(other)
}

/// What a choice made on the sheet does to the stored button `current`, whose
/// choice was `of_form(current)` and whose app-filled look is `from`. `taken` is
/// the form the sheet made for `to`, with its own look and its own parts.
///
/// The look is the person's where they set it: a name they typed, a picture or a
/// colour they chose stay. Else the new choice's own look is taken. The identity
/// (id, group, description) stays. An option stays where the new choice still
/// has it: "Ask me first" always, a limit for a script that stays a script, the
/// holding down for keys only, "Show on and off" and "Press it again to close
/// it" while it stays what it was, the extra words of a program that stays the
/// same program. The program that keys go to is the one `taken` names.
pub fn made_form(current: &MacroForm, from: &Filled, taken: &MacroForm, to: Choice) -> MacroForm {
    let was = choices::of_form(current);
    let mut form = taken.clone();
    form.id.clone_from(&current.id);
    form.group.clone_from(&current.group);
    form.place = current.place;
    form.description.clone_from(&current.description);

    let app = app_look(current, from);
    if current.label != app.name && !choices::NOT_SET_UP.contains(&current.label.trim()) {
        form.label.clone_from(&current.label);
    }
    // A colour from a logo is not one the person chose.
    if current.look_from.is_none() && !current.colour.eq_ignore_ascii_case(&app.colour) {
        form.colour.clone_from(&current.colour);
    }
    if !(current.icon.is_empty() || current.icon == format!(":{}", app.picture)) {
        form.icon.clone_from(&current.icon);
        form.site_icon.clone_from(&current.site_icon);
    }

    // A wheel, a slider or one of a few is never asked first: there is no press to ask about.
    form.confirm = if matches!(to, Choice::Level | Choice::Few) {
        false
    } else if was != to && matches!(to, Choice::Sleep | Choice::Lock) {
        taken.confirm
    } else {
        current.confirm
    };
    // One of a few changed to another one keeps the outputs the person chose.
    if was == Choice::Few && to == Choice::Few {
        form.few.clone_from(&current.few);
    }
    form.hold = to == Choice::Keys && current.hold;
    // The program keys go to is chosen on the keys page, so `taken` says it.
    form.to = (to == Choice::Keys).then(|| taken.to.clone()).flatten();
    // The same for a mic's program: it is kept while the button stays a mic button, held or pressed.
    form.of = if matches!(form.kind, MacroKind::Mic | MacroKind::Talk) {
        current.of.clone()
    } else {
        None
    };
    // The warning of an AI limit is set in the column: another provider or window keeps it.
    if let (Some(info), Some(new)) = (current.info.as_ref(), form.info.as_mut())
        && info.shows == Shows::Limit
        && new.shows == Shows::Limit
    {
        new.warn_over = info.warn_over;
    }

    let same_mic =
        matches!(was, Choice::Mic | Choice::Sound) && matches!(to, Choice::Mic | Choice::Sound);
    if same_mic {
        form.device.clone_from(&current.device);
    }

    // On and off is about the button, not about which keys or which script.
    let pressed = matches!(to, Choice::Program | Choice::Keys | Choice::Script);
    form.switch = match &current.switch {
        Some(switch) if pressed && was == to => {
            let mut switch = switch.clone();
            // A button that is on while its own program runs: another program is
            // now the one. A way that names something else stays.
            if to == Choice::Program && switch.when == running(&current.program) {
                switch.when = running(&form.program);
            }
            Some(switch)
        }
        _ => taken.switch.clone(),
    };

    // What the window cannot show stays as it is, whatever is chosen: the folder a
    // program starts in, its environment and its time limit. A program's words stay
    // when the same program is chosen again.
    if matches!(to, Choice::Program | Choice::Folder) {
        form.cwd.clone_from(&current.cwd);
        form.env.clone_from(&current.env);
        form.program_limit = current.program_limit;
    }
    // A file chosen again for one that runs quietly goes on running quietly, with its limit.
    if to == Choice::Open && current.quiet && crate::buttons::open_file::seen(&form.file).quiet_fits
    {
        form.quiet = true;
        form.timeout.clone_from(&current.timeout);
    }
    let same_program = first_word(&current.program).is_some()
        && first_word(&current.program) == first_word(&taken.program);
    if to == was && to == Choice::Program && same_program {
        form.program.clone_from(&current.program);
    }
    if to == was && to == Choice::Script {
        form.interpreter = taken.interpreter.or(current.interpreter);
        form.timeout.clone_from(&current.timeout);
    }
    // The same program, file or website keeps the logo it has, under an own colour too.
    let has_logo = current.icon.is_empty() && current.site_icon.is_some();
    if has_logo && opens_same(current, &form) {
        form.icon.clear();
        form.colour.clone_from(&current.colour);
        form.site_icon.clone_from(&current.site_icon);
        form.look_from = current.look_from;
    }
    form
}

/// The name, picture and colour the app fills in for `current` before the person sets
/// them. A wheel of keys and one of a few have their own, which `from` does not know.
struct AppLook {
    name: String,
    picture: String,
    colour: String,
}

fn app_look(current: &MacroForm, from: &Filled) -> AppLook {
    let own_wheel = current
        .level
        .as_ref()
        .is_some_and(|level| level.of == LevelOf::Keys);
    if own_wheel {
        return AppLook {
            name: level::WHEEL_OF_KEYS_NAME.into(),
            picture: level::WHEEL_OF_KEYS_PICTURE.into(),
            colour: super::results::BLUE.into(),
        };
    }
    if choices::of_form(current) == Choice::Few {
        return AppLook {
            name: few_pick::NAME.into(),
            picture: few_pick::PICTURE.into(),
            colour: super::results::BLUE.into(),
        };
    }
    if let Some((name, picture, colour)) = super::app_pick::own_look(current) {
        return AppLook {
            name,
            picture: picture.into(),
            colour: colour.into(),
        };
    }
    AppLook {
        name: from.name.clone(),
        picture: from.picture.to_string(),
        colour: from.colour.to_string(),
    }
}

/// Whether `result` is what the stored button `current` does: the same keys, the
/// same address, the same program or folder, the same sound or PC action. This
/// is what "Now" is marked on.
pub fn same_target(result: &MacroForm, current: &MacroForm) -> bool {
    result.kind == current.kind
        && result.file == current.file
        && result.chord == current.chord
        && stored_address(&result.url) == stored_address(&current.url)
        && match (target_of(result), target_of(current)) {
            (Some(a), Some(b)) => a == b,
            // A line that cannot be read is what nothing is: it is never "Now".
            _ => false,
        }
}

/// What a command form starts, for `same_target`: a folder's path, or else the
/// first word of the program's line. Other kinds have none.
fn target_of(form: &MacroForm) -> Option<String> {
    if form.kind != MacroKind::Command {
        return Some(String::new());
    }
    choices::folder_path(form).or_else(|| first_word(&form.program))
}

/// "It is on while the program of `line` runs."
fn running(line: &str) -> Option<When> {
    let mut words = split_line(line).unwrap_or_default().into_iter();
    let command = words.next()?;
    Some(When::Running {
        command,
        args: words.collect(),
    })
}

/// The program of a command line, the first of its words (a quoted path with
/// spaces is one word). None when the line cannot be read.
fn first_word(line: &str) -> Option<String> {
    split_line(line).ok()?.into_iter().next()
}

/// Whether a result is what the button being changed does already: its tile is
/// marked "Now". A result that leads to a page of the way is never what it does.
pub fn now_of(found: &Found, change: Option<&Change>) -> bool {
    match (&found.lead, change) {
        (Lead::Form(form), Some(change)) => same_target(form, &change.form),
        // A level's tile is marked when the stored button is that level: the same
        // kind, and for a volume of one program the same program.
        (Lead::Page(Page::Use(pick)), Some(change)) => {
            level_is(pick.of, pick.only.as_ref(), change)
        }
        (Lead::Page(Page::VolumeOf), Some(change)) => level_is(LevelOf::Program, None, change),
        _ => false,
    }
}

/// Whether the stored button `change` is a level of `of`, for `only` (a program's command).
fn level_is(of: LevelOf, only: Option<&KeysTo>, change: &Change) -> bool {
    let Some(level) = change.form.level.as_ref() else {
        return false;
    };
    if change.choice != Choice::Level || level.of != of {
        return false;
    }
    match only {
        Some(program) => level.command == program.command && level.args == program.args,
        // A volume of one program's tile is the page of any program's level.
        None => true,
    }
}

#[cfg(test)]
#[path = "change_tests.rs"]
mod tests;
