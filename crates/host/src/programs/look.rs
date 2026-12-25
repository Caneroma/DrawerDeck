//! What the PC shows of programs as one look: which programs record from an
//! input, use a camera, run, or play sound, each with the name the stored way
//! finds it by, the name shown, and since when. Comparing looks taken before,
//! during and after a change says which program made the change. Nothing seen
//! is logged, stored or sent: a look is kept in memory only.

#[cfg(target_os = "linux")]
use super::records::same_name;
use super::{MicUser, Program, clean_name};
use crate::macros::When;

#[cfg(any(target_os = "linux", test))]
pub(crate) mod tasks;

/// Where a program is seen, in the order a candidate is chosen by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Records,
    Camera,
    Running,
    Plays,
}

/// One program seen in one way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub way: Way,
    /// Its place in the program list; none when it is not one of the PC's programs.
    pub program: Option<usize>,
    /// The name that the stored way finds it again by.
    pub name: String,
    /// The name as it is shown.
    pub shown: String,
    /// Since when, in milliseconds since 1970: since its oldest process for a
    /// running program, else since the look.
    pub since_ms: u64,
    /// For a running program: the command that starts it.
    pub command: String,
    /// For a running program: the arguments that start it.
    pub args: Vec<String>,
}

impl Seen {
    /// Whether it is one of the PC's programs in the list.
    pub fn listed(&self) -> bool {
        self.program.is_some()
    }
}

/// One look at the PC.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Look {
    pub seen: Vec<Seen>,
    /// The ways that could not be read in this look.
    pub unread: Vec<Way>,
}

/// What the comparison says made the change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    One(Seen),
    /// Several that are the best of their rank, by their names.
    Several(Vec<Seen>),
    Nothing,
}

/// The rank of a way a program is seen in; the lower is chosen first: records,
/// then a camera, then a listed program that runs, an unlisted one, and last a
/// program that plays sound.
fn rank(seen: &Seen) -> u8 {
    match (seen.way, seen.listed()) {
        (Way::Records, _) => 0,
        (Way::Camera, _) => 1,
        (Way::Running, true) => 2,
        (Way::Running, false) => 3,
        (Way::Plays, _) => 4,
    }
}

/// What makes a program the same one in every look: its place in the list, or
/// else its name without case.
fn key(seen: &Seen) -> String {
    match seen.program {
        Some(index) => format!("program {index}"),
        None => seen.name.to_lowercase(),
    }
}

/// Whether two sightings are the same program seen in the same way.
fn same(a: &Seen, b: &Seen) -> bool {
    a.way == b.way && key(a) == key(b)
}

/// The ways a look can read, in the order they are named.
const WAYS: [Way; 4] = [Way::Records, Way::Camera, Way::Running, Way::Plays];

/// Whether a look can be compared at all: it read at least one of the ways. A
/// look that read none says nothing about the change, and the window looks again.
pub fn readable(look: &Look) -> bool {
    WAYS.iter().any(|way| !look.unread.contains(way))
}

/// Whether `way` could be read in every one of the looks given.
fn read_in_all(way: Way, looks: &[&Look]) -> bool {
    looks.iter().all(|look| !look.unread.contains(&way))
}

/// The programs that changed during the watching: seen in two looks one after
/// the other, not seen before, and, when `after` is given, not seen after either.
/// The way must be read in those looks and in the looks before and after; a way
/// that could not be read in any other look changes nothing. A program that is a
/// candidate in two ways is kept once, by its better way.
fn candidates(before: &Look, during: &[Look], after: Option<&Look>) -> Vec<Seen> {
    let seen_before = |seen: &Seen| before.seen.iter().any(|other| same(other, seen));
    let seen_after =
        |seen: &Seen| after.is_some_and(|look| look.seen.iter().any(|other| same(other, seen)));
    let mut best: std::collections::BTreeMap<String, Seen> = std::collections::BTreeMap::new();
    for pair in during.windows(2) {
        for seen in &pair[1].seen {
            let twice = pair[0].seen.iter().any(|earlier| same(earlier, seen));
            let mut looks = vec![before, &pair[0], &pair[1]];
            looks.extend(after);
            let read = read_in_all(seen.way, &looks);
            if !twice || !read || seen_before(seen) || seen_after(seen) {
                continue;
            }
            let keep = match best.get(&key(seen)) {
                Some(current) => rank(seen) < rank(current),
                None => true,
            };
            if keep {
                best.insert(key(seen), seen.clone());
            }
        }
    }
    best.into_values().collect()
}

/// The programs that have changed so far in the looks taken during the watching:
/// seen in two looks one after the other and not before. Nothing is said about
/// the look after; the window asks this while the change is still going on.
pub fn appeared(before: &Look, during: &[Look]) -> Vec<Seen> {
    candidates(before, during, None)
}

/// Whether two sightings are the same program in the same way.
pub fn same_program(a: &Seen, b: &Seen) -> bool {
    same(a, b)
}

/// The change that the looks before, during and after show. A program is a
/// candidate in a way when it was not seen that way before, was seen that way in
/// two looks one after the other during the change, and is not seen that way
/// after it. The best rank is named: one program, or several that change together.
pub fn compare(before: &Look, during: &[Look], after: &Look) -> Verdict {
    let candidates = candidates(before, during, Some(after));
    let Some(top) = candidates.iter().map(rank).min() else {
        return Verdict::Nothing;
    };
    let mut top_ranked: Vec<Seen> = candidates
        .into_iter()
        .filter(|seen| rank(seen) == top)
        .collect();
    match top_ranked.len() {
        0 => Verdict::Nothing,
        1 => Verdict::One(top_ranked.remove(0)),
        _ => Verdict::Several(top_ranked),
    }
}

/// The way a button stores for a candidate, so that the way finds it again.
pub fn when_of(seen: &Seen) -> When {
    match seen.way {
        Way::Records => When::Records {
            program: seen.name.clone(),
        },
        Way::Camera => When::Camera {
            program: seen.name.clone(),
        },
        Way::Plays => When::Plays {
            program: seen.name.clone(),
        },
        Way::Running => When::Running {
            command: seen.command.clone(),
            args: seen.args.clone(),
        },
    }
}

/// For each name: whether a program of that name has a camera open now. None
/// where the processes cannot be read.
#[cfg(target_os = "linux")]
pub async fn cameras_in_use(names: &[String]) -> Vec<Option<bool>> {
    let own = std::process::id();
    let users = tokio::task::spawn_blocking(move || {
        tasks::read_tasks(std::path::Path::new("/proc"))
            .map(|tasks| tasks::camera_users(&tasks, &[], own))
    })
    .await
    .ok()
    .flatten();
    in_use(names, users.as_deref())
}

/// For each name: whether a program of that name plays sound now. None where
/// the sound server cannot be read.
#[cfg(target_os = "linux")]
pub async fn plays_in_use(names: &[String]) -> Vec<Option<bool>> {
    let users = super::records::mic_users::playback_users(&[]).await;
    in_use(names, users.as_deref())
}

#[cfg(target_os = "linux")]
fn in_use(names: &[String], users: Option<&[MicUser]>) -> Vec<Option<bool>> {
    match users {
        Some(users) => names
            .iter()
            .map(|name| Some(users.iter().any(|user| same_name(name, &user.name))))
            .collect(),
        None => vec![None; names.len()],
    }
}

/// The look that the parts of one moment make. Each part is None when its way
/// could not be read; `running` holds the programs that run, with since when.
pub fn assemble(
    now_ms: u64,
    programs: &[Program],
    running: Option<Vec<(MicUser, u64)>>,
    recordings: Option<Vec<MicUser>>,
    cameras: Option<Vec<MicUser>>,
    playbacks: Option<Vec<MicUser>>,
) -> Look {
    let mut seen = Vec::new();
    let mut unread = Vec::new();
    match running {
        Some(users) => seen.extend(users.iter().map(|(user, since)| {
            let (command, args) = match user.program.and_then(|index| programs.get(index)) {
                Some(program) => (program.command.clone(), program.args.clone()),
                None => (user.name.clone(), Vec::new()),
            };
            seen_of(Way::Running, user, programs, *since, command, args)
        })),
        None => unread.push(Way::Running),
    };
    for (way, users) in [
        (Way::Records, recordings),
        (Way::Camera, cameras),
        (Way::Plays, playbacks),
    ] {
        match users {
            Some(users) => seen.extend(
                users
                    .iter()
                    .map(|user| seen_of(way, user, programs, now_ms, String::new(), Vec::new())),
            ),
            None => unread.push(way),
        }
    }
    Look { seen, unread }
}

fn seen_of(
    way: Way,
    user: &MicUser,
    programs: &[Program],
    since_ms: u64,
    command: String,
    args: Vec<String>,
) -> Seen {
    let listed_name = user
        .program
        .and_then(|index| programs.get(index))
        .map(|program| clean_name(&program.name))
        .filter(|name| !name.is_empty());
    Seen {
        way,
        program: user.program,
        name: user.name.clone(),
        shown: listed_name.unwrap_or_else(|| clean_name(&user.name)),
        since_ms,
        command,
        args,
    }
}

/// Milliseconds since 1970 now.
fn now_ms() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |time| {
        u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
    })
}

/// One look at the PC now. Each way is read in this app's way: from `/proc` and
/// the sound server on Linux, from the sessions and processes on Windows.
/// What cannot be read is named in `unread`, and is no candidate.
pub async fn look(programs: &[Program]) -> Look {
    let now = now_ms();
    let own = std::process::id();
    #[cfg(target_os = "linux")]
    {
        let tasks = tasks::read_tasks(std::path::Path::new("/proc"));
        let running = tasks
            .as_deref()
            .map(|tasks| tasks::running_users(tasks, programs, own));
        let cameras = tasks
            .as_deref()
            .map(|tasks| tasks::camera_users(tasks, programs, own));
        let recordings = super::mic_users(programs).await;
        let playbacks = super::records::mic_users::playback_users(programs).await;
        assemble(now, programs, running, recordings, cameras, playbacks)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = own;
        let running = super::running(programs)
            .into_iter()
            .map(|index| {
                let user = MicUser {
                    name: programs[index].name.clone(),
                    program: Some(index),
                };
                (user, now)
            })
            .collect();
        let recordings = super::mic_users(programs).await;
        assemble(now, programs, Some(running), recordings, None, None)
    }
}

#[cfg(test)]
mod tests;
