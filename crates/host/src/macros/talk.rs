//! Hold to talk: while a finger holds a `talk` button, the PC's microphone is
//! opened (or muted, `while_held = "muted"`), and when the finger goes it goes the
//! other way. The mic is set with the same probes as a mic button (`toggle_mute`,
//! or `toggle_program_mic` for `[macros.of]`) and read back. A try that did not
//! work is tried again after 200 ms, 1 s and 3 s; then the button's state says
//! unknown and nothing is claimed.
//!
//! One microphone, not one button: every hold and every talk button on the same
//! microphone count together. While a hold is on, a `muted` hold wins over an
//! `open` one; with no hold, the mic rests muted when any of its buttons is an
//! `open` one.
//!
//! Whatever ends a hold closes the mic: the release, the connection's end (also a
//! cut in the middle of a hold), five seconds without a word from the device,
//! five minutes of finger time (a kept mic has no such limit), the device's right
//! taken, the button deleted or changed, and its program quitting. `end_talks`
//! ends every hold at once when the host ends. Nothing here is logged: who held a
//! button, and when, stays in memory.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::{Mutex as AsyncMutex, watch};
use tokio::time::Instant;

use super::OfMic;
use super::registry::{MacroDefinition, MacroKind, WhileHeld};
use super::service::MacroService;
use super::state::{Command, StateProbes, TalkFlags};
use crate::input::HoldTimes;
use crate::media::mute::Side;

/// The message a `RunMacro` for a talk button gets: it is held, not run.
pub(super) const TALK_NOT_RUN: &str = "A talk button is held, not run";

/// How often a hold checks that its button and its program are still as they were.
const CHECK_EVERY: Duration = Duration::from_secs(1);

/// The tries after the first one that did not work: 200 ms, 1 s and 3 s later.
const RETRY_AFTER: [Duration; 3] = [
    Duration::from_millis(200),
    Duration::from_secs(1),
    Duration::from_secs(3),
];

/// The microphone a talk button sets: the PC's own (none), or one program's.
pub(super) type Mic = Option<Command>;

/// One hold of a talk button by one connection.
struct Hold {
    token: u64,
    macro_id: String,
    while_held: WhileHeld,
    mic: Mic,
    /// The finger has gone and the mic stays open (slide up while held).
    kept: bool,
}

/// A hold that has ended, as far as the mic needs to know.
pub(super) struct Removed {
    pub macro_id: String,
    pub while_held: WhileHeld,
    pub mic: Mic,
    /// Another hold of the same button is still there.
    pub button_has_others: bool,
}

/// The holds of the talk buttons, and the changes of each microphone.
#[derive(Default)]
pub(super) struct Talks {
    holds: Mutex<Vec<Hold>>,
    next: AtomicU64,
    /// Counts the changes of each microphone. A try that is no longer the newest
    /// for its microphone gives up: the change that came later does the work.
    changes: Mutex<HashMap<Mic, u64>>,
    /// One change of a microphone at a time.
    turn: AsyncMutex<()>,
}

impl Talks {
    fn lock_holds(&self) -> MutexGuard<'_, Vec<Hold>> {
        self.holds.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_changes(&self) -> MutexGuard<'_, HashMap<Mic, u64>> {
        self.changes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn changed(&self, mic: &Mic) {
        *self.lock_changes().entry(mic.clone()).or_default() += 1;
    }

    /// How many times the microphone has changed of holds so far.
    fn change_count(&self, mic: &Mic) -> u64 {
        self.lock_changes().get(mic).copied().unwrap_or(0)
    }

    /// Adds a hold and returns its token.
    fn add(&self, macro_id: &str, while_held: WhileHeld, mic: Mic) -> u64 {
        let token = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        self.lock_holds().push(Hold {
            token,
            macro_id: macro_id.to_string(),
            while_held,
            mic: mic.clone(),
            kept: false,
        });
        self.changed(&mic);
        token
    }

    /// Whether the hold with `token` is still there.
    fn holds(&self, token: u64) -> bool {
        self.lock_holds().iter().any(|hold| hold.token == token)
    }

    fn is_kept(&self, token: u64) -> bool {
        self.lock_holds()
            .iter()
            .any(|hold| hold.token == token && hold.kept)
    }

    fn set_kept(&self, token: u64, kept: bool) {
        for hold in self
            .lock_holds()
            .iter_mut()
            .filter(|hold| hold.token == token)
        {
            hold.kept = kept;
        }
    }

    /// Ends the hold; None when it had ended already.
    pub(super) fn remove(&self, token: u64) -> Option<Removed> {
        let mut holds = self.lock_holds();
        let at = holds.iter().position(|hold| hold.token == token)?;
        let hold = holds.remove(at);
        let button_has_others = holds.iter().any(|other| other.macro_id == hold.macro_id);
        drop(holds);
        self.changed(&hold.mic);
        Some(Removed {
            macro_id: hold.macro_id,
            while_held: hold.while_held,
            mic: hold.mic,
            button_has_others,
        })
    }

    /// Ends every hold; what they were is returned, so that the mics can be set.
    pub(super) fn drain(&self) -> Vec<Removed> {
        let holds: Vec<Hold> = self.lock_holds().drain(..).collect();
        holds
            .into_iter()
            .map(|hold| {
                self.changed(&hold.mic);
                Removed {
                    macro_id: hold.macro_id,
                    while_held: hold.while_held,
                    mic: hold.mic,
                    button_has_others: false,
                }
            })
            .collect()
    }

    /// Whether the microphone should be open now. `rest` is what the talk buttons
    /// of the microphone are, for when nothing holds it.
    fn mic_open(&self, mic: &Mic, rest: &[WhileHeld]) -> bool {
        let on: Vec<WhileHeld> = self
            .lock_holds()
            .iter()
            .filter(|hold| &hold.mic == mic)
            .map(|hold| hold.while_held)
            .collect();
        if on.is_empty() {
            !rest.contains(&WhileHeld::Open)
        } else {
            on.iter().all(|held| *held == WhileHeld::Open)
        }
    }
}

/// The microphone a talk button sets.
fn mic_of(definition: &MacroDefinition) -> Mic {
    definition
        .of
        .as_ref()
        .map(|of| (of.command.clone(), of.args.clone()))
}

/// What the talk buttons on `mic` are, and their ids, with the ones that ended too.
fn rest_of(
    service: &MacroService,
    mic: &Mic,
    extra: &[WhileHeld],
    extra_ids: &[String],
) -> (Vec<WhileHeld>, Vec<String>) {
    let mut rest: Vec<WhileHeld> = extra.to_vec();
    let mut ids: Vec<String> = extra_ids.to_vec();
    for definition in service.definitions() {
        if definition.allowed && definition.kind == MacroKind::Talk && &mic_of(&definition) == mic {
            rest.push(definition.while_held.unwrap_or_default());
            ids.push(definition.id.clone());
        }
    }
    (rest, ids)
}

/// Sets the mic to `open` (or muted) and reads it back. False when it could not
/// be set, or could not be read afterwards: nothing is then claimed.
async fn set_mic(probes: &dyn StateProbes, mic: Mic, open: bool) -> bool {
    match mic {
        None => {
            if probes.muted(Side::Mic, None).await == Some(!open) {
                return true;
            }
            probes.toggle_mute(Side::Mic, None).await
                && probes.muted(Side::Mic, None).await == Some(!open)
        }
        Some(program) => {
            let now = probes
                .program_mics(vec![program.clone()])
                .await
                .first()
                .copied()
                .unwrap_or(OfMic::Unreadable);
            let wanted = if open { OfMic::Live } else { OfMic::Muted };
            if now == wanted {
                return true;
            }
            // Not recording, or unreadable: a press would not be known to work.
            if matches!(now, OfMic::Not | OfMic::Unreadable) {
                return false;
            }
            probes.toggle_program_mic(program.clone()).await
                && probes.program_mics(vec![program]).await.first() == Some(&wanted)
        }
    }
}

/// One try to set the microphone to what its holds want now. True when it worked;
/// the buttons on it then say so.
async fn settle_now(
    service: &MacroService,
    mic: &Mic,
    extra: &[WhileHeld],
    extra_ids: &[String],
) -> bool {
    let (rest, ids) = rest_of(service, mic, extra, extra_ids);
    let talks = service.talks();
    let worked = {
        let _turn = talks.turn.lock().await;
        let open = talks.mic_open(mic, &rest);
        match service.state_probes() {
            Some(probes) => set_mic(probes.as_ref(), mic.clone(), open).await,
            None => false,
        }
    };
    if worked {
        for id in &ids {
            service.set_talk_flags(id, |flags| flags.unknown = false);
        }
    }
    worked
}

/// Sets the mic after a change: at once, and when that does not work, again and
/// again (see `RETRY_AFTER`) in the background, as long as nothing newer changed it.
async fn apply(service: &MacroService, mic: Mic, extra: Vec<WhileHeld>, extra_ids: Vec<String>) {
    let mine = service.talks().change_count(&mic);
    if settle_now(service, &mic, &extra, &extra_ids).await {
        service.poke_states();
        return;
    }
    let service = service.clone();
    tokio::spawn(async move {
        for wait in RETRY_AFTER {
            tokio::time::sleep(wait).await;
            if service.talks().change_count(&mic) != mine {
                return;
            }
            if settle_now(&service, &mic, &extra, &extra_ids).await {
                service.poke_states();
                return;
            }
        }
        if service.talks().change_count(&mic) == mine {
            let (_, ids) = rest_of(&service, &mic, &extra, &extra_ids);
            for id in &ids {
                service.set_talk_flags(id, |flags| flags.unknown = true);
            }
        }
    });
}

/// Ends the hold `token`; the mic follows the holds that are left.
async fn end(service: &MacroService, token: u64, by_link: bool) {
    let Some(removed) = service.talks().remove(token) else {
        return;
    };
    if by_link && !removed.button_has_others {
        service.set_talk_flags(&removed.macro_id, |flags| flags.closed_by_link = true);
    }
    apply(
        service,
        removed.mic,
        vec![removed.while_held],
        vec![removed.macro_id],
    )
    .await;
}

/// Whether the button of a hold is still the talk button it was held as, and its
/// program is still open. A program that has quit ends the hold.
async fn still_as_held(service: &MacroService, macro_id: &str, held_as: &(WhileHeld, Mic)) -> bool {
    let Some(definition) = service.definition(macro_id) else {
        return false;
    };
    if definition.kind != MacroKind::Talk
        || definition.while_held.unwrap_or_default() != held_as.0
        || mic_of(&definition) != held_as.1
    {
        return false;
    }
    let (Some(program), Some(probes)) = (&held_as.1, service.state_probes()) else {
        return true;
    };
    // Unreadable is not quitting: nothing is claimed either way.
    !matches!(
        probes.open_since(vec![program.clone()]).await,
        Some(open) if open.first() == Some(&None)
    )
}

/// Watches one hold: it ends after `times.silence` without a word from the
/// device, and after `times.max` of finger time at the latest (a kept mic does
/// not count), and when the button or its program is no longer as it was.
async fn watch_hold(
    service: MacroService,
    macro_id: String,
    token: u64,
    held_as: (WhileHeld, Mic),
    times: HoldTimes,
    mut words: watch::Receiver<Instant>,
) {
    let mut finger = Duration::ZERO;
    let mut last = Instant::now();
    loop {
        let now = Instant::now();
        if !service.talks().is_kept(token) {
            finger += now.saturating_duration_since(last);
        }
        last = now;
        if finger >= times.max {
            end(&service, token, false).await;
            return;
        }
        let silent_at = *words.borrow() + times.silence;
        if now >= silent_at {
            end(&service, token, false).await;
            return;
        }
        let wake = (now + CHECK_EVERY).min(silent_at);
        tokio::select! {
            () = tokio::time::sleep_until(wake) => {
                if !still_as_held(&service, &macro_id, &held_as).await {
                    end(&service, token, false).await;
                    return;
                }
            }
            changed = words.changed() => {
                if changed.is_err() {
                    return;
                }
            }
        }
    }
}

/// A hold of a talk button by one connection. Letting go, or dropping it, ends
/// the hold; the mic follows the holds that are left.
pub struct TalkHold {
    service: MacroService,
    token: u64,
    words: watch::Sender<Instant>,
    /// Ended already: nothing more is done when it is dropped.
    ended: bool,
}

impl TalkHold {
    /// The finger is still there. False when the hold has ended already.
    pub fn refresh(&self) -> bool {
        let held = self.service.talks().holds(self.token);
        if held {
            self.words.send_replace(Instant::now());
        }
        held
    }

    /// Whether the finger has gone and the mic is kept open.
    pub fn is_kept(&self) -> bool {
        self.service.talks().is_kept(self.token)
    }

    /// The finger has gone and the mic stays open (slide up while held).
    pub fn keep(&self) {
        self.service.talks().set_kept(self.token, true);
    }

    /// Lets the mic go back to its other state, unless other holds keep it.
    pub async fn let_go(&mut self) {
        if !std::mem::replace(&mut self.ended, true) {
            end(&self.service, self.token, false).await;
        }
    }

    /// Ends the hold because its connection has gone. Does not wait: the router
    /// is being dropped.
    pub fn connection_ended(&mut self) {
        self.finish_in_background(true);
    }

    /// Ends the hold without waiting, as a release of the hold would.
    fn finish_in_background(&mut self, by_link: bool) {
        if std::mem::replace(&mut self.ended, true) {
            return;
        }
        let service = self.service.clone();
        let token = self.token;
        if let Ok(handle) = Handle::try_current() {
            handle.spawn(async move { end(&service, token, by_link).await });
        }
    }
}

impl Drop for TalkHold {
    fn drop(&mut self) {
        self.finish_in_background(false);
    }
}

impl MacroService {
    /// Starts a hold of the talk button `macro_id`: the mic goes to its held state
    /// before this returns, or is tried again in the background. Refused for any
    /// other button.
    pub async fn hold_talk(
        &self,
        macro_id: &str,
        times: HoldTimes,
    ) -> Result<TalkHold, super::MacroError> {
        let definition = self
            .definition(macro_id)
            .ok_or_else(|| super::MacroError::NotFound(macro_id.to_string()))?;
        definition.check_allowed()?;
        if definition.kind != MacroKind::Talk {
            return Err(super::MacroError::InvalidConfig(
                "not a talk button".to_string(),
            ));
        }
        let while_held = definition.while_held.unwrap_or_default();
        let mic = mic_of(&definition);
        let token = self.talks().add(macro_id, while_held, mic.clone());
        self.set_talk_flags(macro_id, |flags| *flags = TalkFlags::default());
        let (words, received) = watch::channel(Instant::now());
        tokio::spawn(watch_hold(
            self.clone(),
            macro_id.to_string(),
            token,
            (while_held, mic.clone()),
            times,
            received,
        ));
        apply(self, mic, Vec::new(), vec![macro_id.to_string()]).await;
        Ok(TalkHold {
            service: self.clone(),
            token,
            words,
            ended: false,
        })
    }

    /// Ends every hold and sets each microphone to its rest, at once. The host
    /// calls it as it ends, before its runtime stops; a hold that ends later finds
    /// nothing to end.
    pub async fn end_talks(&self) {
        for removed in self.talks().drain() {
            let _ = settle_now(
                self,
                &removed.mic,
                &[removed.while_held],
                &[removed.macro_id],
            )
            .await;
        }
    }
}

#[cfg(test)]
#[path = "talk_tests.rs"]
mod tests;
