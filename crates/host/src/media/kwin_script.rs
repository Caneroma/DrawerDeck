//! The KWin script that tells which window is in front, lists the windows in
//! their stacking order, and puts a window back. KWin runs the script; the
//! script answers over a call to our own connection. What goes into a script's
//! text is only our random word, our own connection's name, and window ids that
//! have been checked to look like KWin's ids. Every answer is taken only from
//! KWin's connection and only for the question it answers: the word it carries.

use std::sync::Mutex;

use tokio::sync::{oneshot, watch};

use super::kwin::KWinWindow;

/// How long a question may wait for KWin's answer.
pub const ANSWER_WITHIN: std::time::Duration = std::time::Duration::from_secs(1);

/// The object of the answers on our connection.
pub const ANSWER_PATH: &str = "/org/drawerdeck/KWinAnswer";
/// The interface of the answers.
pub const ANSWER_INTERFACE: &str = "org.drawerdeck.KWinAnswer";

const FRONT_SCRIPT: &str = r#"// DrawerDeck: which window is in front. The answer carries the word it is given.
var w = workspace.activeWindow;
callDBus("@DEST@", "@PATH@", "@IFACE@", "Front", "@WORD@",
    w ? w.internalId.toString() : "", w ? String(w.pid) : "0", w ? String(w.minimized) : "false");
"#;

const STACK_SCRIPT: &str = r#"// DrawerDeck: the windows in stacking order, bottom first.
var word = "@WORD@";
var all = workspace.stackingOrder || workspace.windowList();
var parts = [];
for (var i = 0; i < all.length; i++) {
    parts.push(all[i].internalId.toString() + " " + String(all[i].pid) + " " + String(all[i].minimized));
}
callDBus("@DEST@", "@PATH@", "@IFACE@", "Stack", word, parts.join(","));
"#;

/// The lasting script: tells the program in front at once and on each window change. It sends the
/// process id and whether a window is there, never a title.
const FOLLOW_SCRIPT: &str = r#"// DrawerDeck: which program is in front, told at once and on each change.
var word = "@WORD@";
function tell() {
    var w = workspace.activeWindow;
    callDBus("@DEST@", "@PATH@", "@IFACE@", "Follow", word, w ? String(w.pid) : "0", w ? "1" : "0");
}
workspace.windowActivated.connect(tell);
tell();
"#;

/// The name KWin knows the lasting script by: a fixed one, so that a copy a crash left is unloaded.
pub const FOLLOW_PLUGIN: &str = "drawerdeck-follow";

const BACK_SCRIPT: &str = r#"// DrawerDeck: brings the window before the program's back to the front.
var before = "@BEFORE@";
var program = "@PROGRAM@";
var all = workspace.windowList();
for (var i = 0; i < all.length; i++) {
    if (before !== "" && all[i].internalId.toString() === before) {
        workspace.activeWindow = all[i];
    }
}
"#;

/// The part of the back script that minimises the program again.
const MINIMISE: &str = r#"for (var j = 0; j < all.length; j++) {
    if (all[j].internalId.toString() === program) {
        all[j].minimized = true;
    }
}
"#;

/// What a question is asked for: the answer carries the same kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    Front,
    Stack,
}

/// KWin's answer to a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Front(Option<KWinWindow>),
    Stack(Vec<KWinWindow>),
}

impl Reply {
    fn question(&self) -> Question {
        match self {
            Self::Front(_) => Question::Front,
            Self::Stack(_) => Question::Stack,
        }
    }
}

/// A window id as KWin writes it: braces around hex digits and hyphens.
pub fn valid_internal_id(id: &str) -> bool {
    id.len() > 2
        && id.len() <= 64
        && id.starts_with('{')
        && id.ends_with('}')
        && id[1..id.len() - 1]
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
}

/// A connection's unique name, such as `:1.42`: a colon, then digits and dots.
pub fn valid_unique_name(name: &str) -> bool {
    name.len() > 2
        && name.len() <= 64
        && name.starts_with(':')
        && name[1..]
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
}

/// A random word of 32 hex digits, made fresh for each question.
pub fn new_word() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn valid_word(word: &str) -> bool {
    word.len() == 32 && word.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn fill(template: &str, word: &str, dest: &str) -> Option<String> {
    (valid_word(word) && valid_unique_name(dest)).then(|| {
        template
            .replace("@DEST@", dest)
            .replace("@PATH@", ANSWER_PATH)
            .replace("@IFACE@", ANSWER_INTERFACE)
            .replace("@WORD@", word)
    })
}

/// The script that asks which window is in front. None when the word or the
/// connection's name is not in the form we make.
pub fn front_script(word: &str, dest: &str) -> Option<String> {
    fill(FRONT_SCRIPT, word, dest)
}

/// The script that lists the windows in stacking order.
pub fn stack_script(word: &str, dest: &str) -> Option<String> {
    fill(STACK_SCRIPT, word, dest)
}

/// The lasting script that tells the program in front on each change. None as `front_script`.
pub fn follow_script(word: &str, dest: &str) -> Option<String> {
    fill(FOLLOW_SCRIPT, word, dest)
}

/// The answer of the lasting script: the process in front (None: no window is there), or None
/// when the answer is not in the form the script makes.
pub fn parse_follow(pid: &str, present: &str) -> Option<Option<u32>> {
    match present {
        "0" => Some(None),
        "1" => pid.parse::<u32>().ok().filter(|pid| *pid > 0).map(Some),
        _ => None,
    }
}

/// The script that activates `before` (none: `""`, nothing is activated) and,
/// when `minimise`, minimises `program`. None when an id is not a window id.
pub fn back_script(before: &str, program: &str, minimise: bool) -> Option<String> {
    if !before.is_empty() && !valid_internal_id(before) {
        return None;
    }
    if !valid_internal_id(program) {
        return None;
    }
    let mut text = BACK_SCRIPT
        .replace("@BEFORE@", before)
        .replace("@PROGRAM@", program);
    if minimise {
        text.push_str(MINIMISE);
    }
    Some(text)
}

/// The answer to "which window is in front": its id, process and state, or none
/// when no window is. None when the answer is not in the form KWin gives.
pub fn parse_front(id: &str, pid: &str, minimized: &str) -> Option<Option<KWinWindow>> {
    if id.is_empty() {
        return (pid == "0").then_some(None);
    }
    let window = window(id, pid, minimized)?;
    Some(Some(window))
}

/// The answer to "the windows in stacking order": `id pid minimised` for each,
/// separated by commas. None when any part is not in that form.
pub fn parse_stack(list: &str) -> Option<Vec<KWinWindow>> {
    if list.is_empty() {
        return Some(Vec::new());
    }
    list.split(',')
        .map(|item| {
            let mut parts = item.split(' ');
            let (id, pid, minimized) = (parts.next()?, parts.next()?, parts.next()?);
            if parts.next().is_some() {
                return None;
            }
            window(id, pid, minimized)
        })
        .collect()
}

fn window(id: &str, pid: &str, minimized: &str) -> Option<KWinWindow> {
    if !valid_internal_id(id) {
        return None;
    }
    let pid: u32 = pid.parse().ok().filter(|pid| *pid > 0)?;
    let minimized = match minimized {
        "true" => true,
        "false" => false,
        _ => return None,
    };
    Some(KWinWindow {
        id: id.to_string(),
        pid,
        minimized,
    })
}

/// The questions that wait for KWin's answer, each with its word, and the lasting script's answers.
#[derive(Default)]
pub struct Answers {
    waiting: Mutex<Vec<Waiting>>,
    following: Mutex<Option<Following>>,
}

/// The lasting script's answers: the process in front, or None when no window is there.
struct Following {
    word: String,
    /// The unique name of KWin's connection: the only sender whose answers are taken.
    kwin: String,
    tx: watch::Sender<Option<Option<u32>>>,
}

struct Waiting {
    word: String,
    question: Question,
    /// The unique name of KWin's connection: the only sender whose answer is taken.
    kwin: String,
    reply: oneshot::Sender<Reply>,
}

impl Answers {
    /// Waits for the answer to the question with `word`, which is of `question`
    /// and may come only from `kwin`, KWin's unique name.
    pub fn expect(&self, word: &str, question: Question, kwin: &str) -> oneshot::Receiver<Reply> {
        let (reply, answer) = oneshot::channel();
        self.lock().push(Waiting {
            word: word.to_string(),
            question,
            kwin: kwin.to_string(),
            reply,
        });
        answer
    }

    /// Stops waiting for `word`: a late answer is then dropped.
    pub fn forget(&self, word: &str) {
        self.lock().retain(|waiting| waiting.word != word);
    }

    /// Hands `reply` to the question it answers. It is taken only when the
    /// sender is the KWin connection the question was asked of, the word is one
    /// that is waited for, and the answer is of that question's kind. Anything
    /// else is dropped and the question goes on waiting.
    pub fn deliver(&self, sender: &str, word: &str, reply: Reply) -> bool {
        let mut waiting = self.lock();
        let Some(index) = waiting.iter().position(|item| item.word == word) else {
            return false;
        };
        let item_ok = waiting[index].kwin == sender && waiting[index].question == reply.question();
        if !item_ok {
            return false;
        }
        let item = waiting.remove(index);
        drop(waiting);
        item.reply.send(reply).is_ok()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Waiting>> {
        self.waiting
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Takes the answers of the lasting script with `word`, from KWin's connection `kwin`. Replaces
    /// the script waited for before; the receiver ends when it is forgotten.
    pub fn expect_follow(&self, word: &str, kwin: &str) -> watch::Receiver<Option<Option<u32>>> {
        let (tx, rx) = watch::channel(None);
        *self.following_lock() = Some(Following {
            word: word.to_string(),
            kwin: kwin.to_string(),
            tx,
        });
        rx
    }

    /// Stops taking the answers with `word`.
    pub fn forget_follow(&self, word: &str) {
        let mut following = self.following_lock();
        if following.as_ref().is_some_and(|item| item.word == word) {
            *following = None;
        }
    }

    /// Hands an answer of the lasting script to its receiver. Taken only from the KWin connection
    /// and for the word that is waited for; anything else is dropped.
    pub fn deliver_follow(&self, sender: &str, word: &str, pid: Option<u32>) -> bool {
        match self.following_lock().as_ref() {
            Some(item) if item.word == word && item.kwin == sender => {
                item.tx.send_replace(Some(pid));
                true
            }
            _ => false,
        }
    }

    fn following_lock(&self) -> std::sync::MutexGuard<'_, Option<Following>> {
        self.following
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(test)]
#[path = "kwin_script_tests.rs"]
mod tests;
