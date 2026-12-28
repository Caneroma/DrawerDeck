//! Authenticated request routing, scope enforcement, error mapping, and
//! per-connection watch forwarders.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use deck_protocol::{
    Ack, Alert, AlertList, Chat, ChatList, ChatProgram, DeckProgram, Envelope, Event, FrontDeck,
    HostConfig, InputEvent, MacroIcon, MacroList, MacroRunAck, MicLevel, NetworkReading, OnAir,
    OpenInfoRequest, PcPlace, PingRequest, Pong, ProtocolError, Request, Response, Scope,
    SetTimerRequest, SetVoicePersonRequest, SetVoiceRequest, SpeedTest, Stream, SystemPowerResult,
    SystemSnapshot, Timer, TimerList, TimerState, UnwatchRequest, UsageSnapshot, VoicePicture,
    WatchRequest, envelope, event, request, response,
};
use thiserror::Error;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;

use crate::alerts::book::Alert as ShownAlert;
use crate::alerts::service::{AlertService, AlertWatch, Rights, TilesWatch};
use crate::apps::AppLinks;
use crate::apps::Does;
use crate::apps::discord::{self, DiscordLink, NOT_FOR_DEVICE};
use crate::apps::tap::{Refusal, Tap, refusal};
use crate::apps::{AppLink, AppName};
use crate::asks::service::{AskService, AskWatch, OwnedView};
use crate::asks::wire;
use crate::chats::{ChatService, ChatView, ChatWatch};
use crate::connections::{CALENDAR, Connections, DISCORD, GITHUB, SCRIPTS};
use crate::follow::{self, FrontService, FrontWatch};
use crate::infos::InfoRights;
use crate::infos::service::InfoService;
use crate::input::{HoldTimes, Holding, InputController};
use crate::layout::LayoutStore;
use crate::levels::{LevelError, LevelService};
use crate::macros::TalkHold;
use crate::macros::few::FewSpec;
use crate::macros::icons::{SiteIcon, sniff_icon_mime};
use crate::macros::level::LevelSpec;
use crate::macros::registry::MacroKind;
use crate::macros::{MacroDefinition, MacroError, MacroService};
use crate::media::mute::Side;
use crate::media::{MediaCommand, MediaError, MediaService, MediaSnapshotData};
use crate::mic::{MicService, MicWatch};
use crate::network::{NetworkService, NetworkWatch};
use crate::on_air::{OnAirService, OnAirWatch};
use crate::power::{PowerAction, PowerBackend, PowerError};
use crate::server::encode_message;
use crate::show_on_pc::{self, ShowOnPc, WishOutcome};
use crate::speed::{SpeedService, SpeedWatch};
use crate::system::SystemService;
use crate::timers::service::TimerError;
use crate::timers::{Phase, TimerService, View};
use crate::usage::{UsageError, UsageService, WatcherGuard};

/// What a mute of the mic says when the PC cannot change it.
const MIC_NOT_CHANGED: &str = "The PC did not change the mic.";
/// How long each step of ending the chats stream may take: the forwarder to end
/// before it is aborted, and the empty list to find room in the queue.
const CHATS_END_LIMIT: std::time::Duration = std::time::Duration::from_secs(2);
/// Media control requests allowed per connection: a burst of 20, refilled at 20 per second.
const MEDIA_CONTROL_BURST: f64 = 20.0;
const MEDIA_CONTROL_PER_SECOND: f64 = 20.0;

/// Fatal protocol violations that end an authenticated connection.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RouterError {
    #[error("protocol violation: {0}")]
    Protocol(&'static str),
}

/// What a tap on an app button asks for.
enum AppAct {
    /// A run of the button, or of one row of its list, with the question the person saw.
    Run {
        row: Option<String>,
        confirm: bool,
        asked: String,
        can: i32,
    },
    /// The scene a one-of-a-few app button chooses (the choice's id, from 1).
    Choose(u32),
    /// The level of a sound button, from 0 to 1.
    Level(f64),
}

/// Services a connection's router reads from. Shared by every connection.
#[derive(Clone)]
pub struct RouterServices {
    pub usage: UsageService,
    pub system: Arc<SystemService>,
    pub macros: MacroService,
    pub media: MediaService,
    pub input: InputController,
    pub layout: Arc<LayoutStore>,
    pub power: Arc<dyn PowerBackend>,
    pub levels: LevelService,
    pub infos: InfoService,
    pub chats: ChatService,
    pub timers: TimerService,
    pub alerts: AlertService,
    pub asks: AskService,
    pub mic: MicService,
    pub network: NetworkService,
    pub speed: SpeedService,
    pub on_air: OnAirService,
    pub front: FrontService,
    pub show_on_pc: show_on_pc::WindowWishes,
    /// The link of each other program (OBS, Docker, Steam); empty until a link is put in.
    pub apps: AppLinks,
}

/// Numbers the connections, so that the key presses one connection turned are
/// dropped when it ends.
static NEXT_CONNECTION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Per-connection router owning the set of active watch forwarders.
pub struct Router {
    usage: UsageService,
    system: Arc<SystemService>,
    macros: MacroService,
    media: MediaService,
    input: InputController,
    /// Mouse buttons this connection pressed and has not released.
    held_buttons: BTreeSet<i32>,
    /// The keys this connection holds, by button. Dropping one lets it go.
    held_keys: HashMap<String, Box<dyn Holding>>,
    /// The talk buttons this connection holds: the mic is held while one is.
    talk_holds: HashMap<String, TalkHold>,
    hold_times: HoldTimes,
    layout: Arc<LayoutStore>,
    /// Set while this connection watches the front stream: its macro lists then carry the decks.
    front_watched: Arc<AtomicBool>,
    power: Arc<dyn PowerBackend>,
    levels: LevelService,
    infos: InfoService,
    apps: AppLinks,
    chats: ChatService,
    timers: TimerService,
    alerts: AlertService,
    mic: MicService,
    network: NetworkService,
    /// Held while this connection watches the system: the network is asked while one device does.
    network_watch: Option<NetworkWatch>,
    speed: SpeedService,
    /// Held while this connection watches the speed test: the last one watching ends a test.
    speed_watch: Option<SpeedWatch>,
    on_air: OnAirService,
    /// Held while this connection watches On air: the PC is read while one device does.
    on_air_watch: Option<OnAirWatch>,
    front: FrontService,
    /// Held while this connection watches the front: the PC is read while one device or deck does.
    front_watch: Option<FrontWatch>,
    show_on_pc: show_on_pc::WindowWishes,
    /// Held while this connection watches the mic level: the mic is open while one device watches.
    mic_watch: Option<MicWatch>,
    /// Held while this connection watches the alerts: the chats are read while one with the right does.
    alerts_watch: Option<AlertWatch>,
    /// Held while this connection watches the asks: the devices with both rights are shown them.
    asks_watch: Option<AskWatch>,
    asks: AskService,
    /// The id of the paired device this connection belongs to: its connections' lists are checked by it.
    device: String,
    /// The task that forwards the chats while they are watched.
    chats_task: Option<tokio::task::JoinHandle<()>>,
    /// This connection, for the key presses it turns.
    connection: u64,
    scopes: Vec<i32>,
    out_tx: mpsc::Sender<Message>,
    watches: HashMap<Stream, oneshot::Sender<()>>,
    /// Held while this connection watches usage; dropping it releases the count.
    usage_watch: Option<WatcherGuard>,
    /// Held while this connection watches media; dropping it releases the count.
    media_watch: Option<WatcherGuard>,
    /// Held while this connection watches the system; dropping it releases the count.
    system_watch: Option<WatcherGuard>,
    /// Held while this connection watches the buttons: their states are read
    /// only while somebody does.
    macros_watch: Option<WatcherGuard>,
    media_limiter: ControlRateLimiter,
}

impl Router {
    pub fn new(services: RouterServices, scopes: Vec<i32>, out_tx: mpsc::Sender<Message>) -> Self {
        Self {
            usage: services.usage,
            system: services.system,
            macros: services.macros,
            media: services.media,
            input: services.input,
            held_buttons: BTreeSet::new(),
            held_keys: HashMap::new(),
            talk_holds: HashMap::new(),
            hold_times: HoldTimes::default(),
            layout: services.layout,
            front_watched: Arc::new(AtomicBool::new(false)),
            power: services.power,
            levels: services.levels,
            infos: services.infos,
            apps: services.apps,
            chats: services.chats,
            timers: services.timers,
            alerts: services.alerts,
            mic: services.mic,
            network: services.network,
            network_watch: None,
            speed: services.speed,
            speed_watch: None,
            on_air: services.on_air,
            front: services.front,
            front_watch: None,
            on_air_watch: None,
            show_on_pc: services.show_on_pc,
            mic_watch: None,
            alerts_watch: None,
            asks_watch: None,
            asks: services.asks,
            device: String::new(),
            chats_task: None,
            connection: NEXT_CONNECTION.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            scopes,
            out_tx,
            watches: HashMap::new(),
            usage_watch: None,
            media_watch: None,
            system_watch: None,
            macros_watch: None,
            media_limiter: ControlRateLimiter::new(),
        }
    }

    /// Handle one decoded envelope from an authenticated client.
    pub async fn handle(&mut self, envelope: Envelope) -> Result<(), RouterError> {
        if envelope.protocol_version != deck_protocol::PROTOCOL_VERSION {
            return Err(RouterError::Protocol("unsupported protocol version"));
        }
        match envelope.body {
            Some(envelope::Body::Request(request)) => self.handle_request(request).await,
            Some(envelope::Body::Input(input)) => {
                self.handle_input(input);
                Ok(())
            }
            Some(_) => Err(RouterError::Protocol(
                "unexpected envelope after authentication",
            )),
            None => Err(RouterError::Protocol("missing envelope body")),
        }
    }

    /// Lets keys go after `times` instead of the usual ones.
    pub fn with_hold_times(mut self, times: HoldTimes) -> Self {
        self.hold_times = times;
        self
    }

    /// The paired device this connection belongs to.
    pub fn with_device(mut self, device: &str) -> Self {
        self.device = device.to_string();
        self
    }

    pub fn holds_button(&self) -> bool {
        !self.held_buttons.is_empty()
    }

    /// Ends this connection's holds; see `InputController::release_held`.
    pub fn release_held_buttons(&mut self) {
        self.input.release_held(&mut self.held_buttons);
    }

    /// Lets go of every mouse button and every key this connection holds. The
    /// talk buttons it holds close their mics, as the connection has ended.
    pub fn release_held(&mut self) {
        self.release_held_buttons();
        self.held_keys.clear();
        for mut hold in self.talk_holds.drain().map(|(_, hold)| hold) {
            hold.connection_ended();
        }
    }

    fn handle_input(&mut self, input: InputEvent) {
        if !self.has_scope(Scope::InputControl) {
            self.log_permission_denied(Scope::InputControl);
            return;
        }
        // Input is fire-and-forget: validation and backend failures are dropped
        // silently and never echoed or logged with event contents.
        let _ = self.input.handle_from(&mut self.held_buttons, &input);
    }

    async fn handle_request(&mut self, request: Request) -> Result<(), RouterError> {
        let id = request.id;
        let Some(body) = request.body else {
            return self
                .send_error(id, ErrorSpec::invalid_argument("Invalid request"))
                .await;
        };

        match body {
            request::Body::Watch(watch) => self.handle_watch(id, watch).await,
            request::Body::Unwatch(unwatch) => self.handle_unwatch(id, unwatch).await,
            request::Body::RefreshUsage(refresh) => {
                if !self.require_scope(id, Scope::UsageRead).await? {
                    return Ok(());
                }
                let usage = self.usage.clone();
                let out_tx = self.out_tx.clone();
                let provider_id = refresh.provider_id;
                tokio::spawn(async move {
                    let filter = if provider_id.is_empty() {
                        None
                    } else {
                        Some(provider_id.as_str())
                    };
                    match usage.refresh(filter).await {
                        Ok(()) => {
                            let _ = send_ack(&out_tx, id).await;
                        }
                        Err(UsageError::RateLimited { retry_after_secs }) => {
                            tracing::info!(
                                provider = ?provider_id,
                                "usage refresh rate limited"
                            );
                            let _ = send_error_with_message(
                                &out_tx,
                                id,
                                "RATE_LIMITED",
                                &rate_limited_message(retry_after_secs),
                                true,
                            )
                            .await;
                        }
                        Err(error) => {
                            let _ =
                                send_error_response(&out_tx, id, usage_error_spec(&error)).await;
                        }
                    }
                });
                Ok(())
            }
            request::Body::RunMacro(run) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                if self.is_app(&run.macro_id) {
                    let act = AppAct::Run {
                        row: None,
                        confirm: run.confirm_acknowledged,
                        asked: run.asked.clone(),
                        can: 0,
                    };
                    return self.app_action(id, &run.macro_id, act).await;
                }
                if let Some(kind) = self
                    .macros
                    .definition(&run.macro_id)
                    .map(|definition| definition.kind)
                    .filter(|kind| {
                        matches!(
                            kind,
                            MacroKind::Level
                                | MacroKind::Few
                                | MacroKind::Music
                                | MacroKind::Limits
                                | MacroKind::Timer
                                | MacroKind::Talk
                                | MacroKind::Info
                        )
                    })
                {
                    let words = match kind {
                        MacroKind::Few => "An output is chosen, not run",
                        MacroKind::Music | MacroKind::Limits => "A tile shows, it is not run",
                        MacroKind::Timer => "A timer is set on its tile, not run",
                        MacroKind::Talk => "A talk button is held, not run",
                        MacroKind::Info => crate::macros::info::INFO_NOT_RUN,
                        _ => "A level is turned, not run",
                    };
                    return self
                        .send_error(id, ErrorSpec::invalid_argument(words))
                        .await;
                }
                let macros = self.macros.clone();
                let out_tx = self.out_tx.clone();
                tokio::spawn(async move {
                    match macros
                        .run_checked(&run.macro_id, run.confirm_acknowledged, run.from_step)
                        .await
                    {
                        Err(MacroError::NotReady(words)) => {
                            let _ =
                                send_error_with_message(&out_tx, id, "NOT_READY", &words, false)
                                    .await;
                        }
                        Err(MacroError::InvalidStep(words)) => {
                            let _ = send_error_with_message(
                                &out_tx,
                                id,
                                "INVALID_ARGUMENT",
                                &words,
                                false,
                            )
                            .await;
                        }
                        Ok(ack) => {
                            let response = Response {
                                id,
                                ok: true,
                                error: None,
                                result: Some(response::Result::RunAck(MacroRunAck {
                                    run_id: ack.run_id,
                                })),
                            };
                            let _ = send_response(&out_tx, response).await;
                        }
                        Err(error) => {
                            let _ =
                                send_error_response(&out_tx, id, macro_error_spec(&error)).await;
                        }
                    }
                });
                Ok(())
            }
            request::Body::StopMacro(stop) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                match self.macros.stop(&stop.macro_id) {
                    Ok(()) => self.send_ack(id).await,
                    Err(error) => self.send_error(id, macro_error_spec(&error)).await,
                }
            }
            // Holding and letting go are done here and not beside the loop, so
            // that they happen in the order they were sent.
            request::Body::HoldKeys(hold) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                if let Some(Err(error)) = self
                    .macros
                    .definition(&hold.macro_id)
                    .map(|definition| definition.check_allowed())
                {
                    return self.send_error(id, macro_error_spec(&error)).await;
                }
                let talk = self
                    .macros
                    .definition(&hold.macro_id)
                    .is_some_and(|definition| definition.kind == MacroKind::Talk);
                let held = if talk {
                    self.hold_talk(&hold.macro_id, hold.again).await
                } else {
                    self.hold_keys(&hold.macro_id, hold.again).await
                };
                match held {
                    Ok(()) => self.send_ack(id).await,
                    Err(spec) => self.send_error(id, spec).await,
                }
            }
            request::Body::ReleaseKeys(release) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                self.held_keys.remove(&release.macro_id);
                // Kept: the mic stays open after the finger has gone, until the next press or release.
                if release.keep {
                    if let Some(hold) = self.talk_holds.get_mut(&release.macro_id) {
                        hold.keep();
                    }
                } else if let Some(mut hold) = self.talk_holds.remove(&release.macro_id) {
                    hold.let_go().await;
                }
                self.send_ack(id).await
            }
            request::Body::SetLevel(set) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                if self.is_app(&set.macro_id) {
                    let act = AppAct::Level(set.value);
                    return self.app_action(id, &set.macro_id, act).await;
                }
                let Some((macro_id, spec)) = self.level_button(id, &set.macro_id).await? else {
                    return Ok(());
                };
                // Spawned, so that the connection goes on reading while the PC is set.
                let levels = self.levels.clone();
                let out_tx = self.out_tx.clone();
                let value = set.value;
                tokio::spawn(async move {
                    let answer = levels.set(&macro_id, &spec, value).await;
                    let _ = send_level_answer(&out_tx, id, answer).await;
                });
                Ok(())
            }
            request::Body::TurnKeys(turn) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                let Some((macro_id, spec)) = self.level_button(id, &turn.macro_id).await? else {
                    return Ok(());
                };
                let answer = self
                    .levels
                    .turn(self.connection, &macro_id, &spec, turn.steps)
                    .await;
                self.answer_level(id, answer).await
            }
            request::Body::AnswerChat(answer) => {
                if !self.require_scope(id, Scope::ChatsAnswer).await? {
                    return Ok(());
                }
                let Some(taken) = wire::answer_of(&answer) else {
                    return self
                        .send_error(id, ErrorSpec::invalid_argument("Invalid answer"))
                        .await;
                };
                match self
                    .asks
                    .answer_chat(&self.device, &answer.ask_id, taken)
                    .await
                {
                    Ok(()) => self.send_ack(id).await,
                    Err(error) => {
                        let (code, message, retryable) = wire::error_of(error);
                        self.send_error(
                            id,
                            ErrorSpec {
                                code,
                                message,
                                retryable,
                            },
                        )
                        .await
                    }
                }
            }
            request::Body::ShowOnPc(show) => {
                if !self.require_scope(id, Scope::ChatsRead).await? {
                    return Ok(());
                }
                let place = match PcPlace::try_from(show.place) {
                    Ok(place @ PcPlace::ChatsAnswer) => place,
                    _ => {
                        return self
                            .send_error(id, ErrorSpec::invalid_argument("Invalid place"))
                            .await;
                    }
                };
                if !self.show_on_pc.has_window() {
                    return self.send_error(id, ErrorSpec::no_window()).await;
                }
                if self
                    .show_on_pc
                    .too_soon(&self.device, std::time::Instant::now())
                {
                    return self.send_ack(id).await;
                }
                // The chats are read first, which can take a moment: the connection goes on meanwhile.
                let chats = self.chats.clone();
                let wishes = self.show_on_pc.clone();
                let out_tx = self.out_tx.clone();
                let device = self.device.clone();
                tokio::spawn(async move {
                    let program = show_on_pc::program_for(&show_on_pc::shown_chats(&chats).await);
                    let wish = ShowOnPc {
                        device_id: device,
                        place,
                        program,
                    };
                    let answer = match wishes.ask(wish, std::time::Instant::now()) {
                        WishOutcome::Sent => {
                            tracing::debug!("a device asked to show a place on the PC");
                            send_ack(&out_tx, id).await
                        }
                        WishOutcome::TooSoon => send_ack(&out_tx, id).await,
                        WishOutcome::NoWindow => {
                            send_error_response(&out_tx, id, ErrorSpec::no_window()).await
                        }
                    };
                    let _ = answer;
                });
                Ok(())
            }
            request::Body::OpenInfo(open) => self.open_info(id, open).await,
            request::Body::RunRow(run) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                let act = AppAct::Run {
                    row: Some(run.row_id.clone()),
                    confirm: run.confirm_acknowledged,
                    asked: run.asked.clone(),
                    can: run.can,
                };
                self.app_action(id, &run.macro_id, act).await
            }
            request::Body::ClearAlerts(clear) => {
                self.alerts
                    .clear(&clear.ids, &self.device, self.alert_rights());
                self.send_ack(id).await
            }
            request::Body::SetTimer(set) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                self.set_timer(id, set).await
            }
            request::Body::StopTimer(stop) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                match self.timers.stop(&stop.macro_id) {
                    Ok(()) => self.send_ack(id).await,
                    Err(error) => self.send_error(id, timer_error_spec(error)).await,
                }
            }
            request::Body::Choose(choose) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                if self.is_app(&choose.macro_id) {
                    let act = AppAct::Choose(choose.choice);
                    return self.app_action(id, &choose.macro_id, act).await;
                }
                let Some((macro_id, spec)) = self.few_button(id, &choose.macro_id).await? else {
                    return Ok(());
                };
                // Spawned, so that the connection goes on reading while the output is chosen.
                let levels = self.levels.clone();
                let out_tx = self.out_tx.clone();
                let choice = choose.choice;
                tokio::spawn(async move {
                    let answer = levels.choose(&macro_id, &spec, choice).await;
                    let _ = send_level_answer(&out_tx, id, answer).await;
                });
                Ok(())
            }
            request::Body::Ping(ping) => self.handle_ping(id, ping).await,
            request::Body::JoinVoice(join) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                self.join_voice(id, &join.channel_id).await
            }
            request::Body::SetVoice(set) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                self.set_voice(id, set).await
            }
            request::Body::SetVoicePerson(person) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                self.set_voice_person(id, person).await
            }
            request::Body::GetVoicePicture(get) => {
                if !self.require_scope(id, Scope::MacrosRead).await? {
                    return Ok(());
                }
                // Only a device on Discord's list, with "Who is in my channel" on, and only a
                // person of the channel the PC is in now; the picture is kept, never fetched here.
                let found = self.discord_listed(AppName::Discord)
                    && discord::may(&self.alerts.connections(), discord::May::Who);
                let picture = found
                    .then(|| {
                        self.apps
                            .discord()
                            .and_then(|link| link.picture_for(&get.picture))
                    })
                    .flatten();
                match picture {
                    Some(png) => {
                        let response = Response {
                            id,
                            ok: true,
                            error: None,
                            result: Some(response::Result::VoicePicture(VoicePicture {
                                picture: get.picture,
                                mime: "image/png".to_string(),
                                data: png.to_vec(),
                            })),
                        };
                        send_response(&self.out_tx, response).await
                    }
                    None => {
                        self.send_error(
                            id,
                            ErrorSpec {
                                code: "NOT_FOUND",
                                message: "Picture not found",
                                retryable: false,
                            },
                        )
                        .await
                    }
                }
            }
            request::Body::MediaControl(control) => {
                if !self.require_scope(id, Scope::InputControl).await? {
                    return Ok(());
                }
                if !self.media_limiter.allow() {
                    return self.send_error(id, ErrorSpec::media_rate_limited()).await;
                }
                let command = match MediaCommand::from_proto(&control) {
                    Ok(command) => command,
                    Err(error) => return self.send_error(id, media_error_spec(&error)).await,
                };
                let mutes = matches!(command, MediaCommand::SetMute(_));
                // Awaited inline so controls reach the player in the order they were sent.
                match self.media.control(command).await {
                    Ok(()) => {
                        if mutes {
                            // A button that shows the mute shows it at once.
                            self.macros.poke_states();
                        }
                        self.send_ack(id).await
                    }
                    Err(error) => self.send_error(id, media_error_spec(&error)).await,
                }
            }
            request::Body::GetMacroIcon(icon) => {
                if !self.require_scope(id, Scope::MacrosRead).await? {
                    return Ok(());
                }
                if icon.macro_id.trim().is_empty() {
                    return self
                        .send_error(id, ErrorSpec::invalid_argument("Invalid macro id"))
                        .await;
                }
                let macros = self.macros.clone();
                let apps = self.apps.clone();
                let out_tx = self.out_tx.clone();
                tokio::spawn(async move {
                    // The icon file is read from disk, and a game's picture from its program's
                    // folder, so the reads run off the async workers.
                    let macro_id = icon.macro_id;
                    let read =
                        tokio::task::spawn_blocking(move || match macros.site_icon(&macro_id) {
                            Ok(icon) => Ok(icon),
                            Err(error) => macros
                                .definition(&macro_id)
                                .and_then(|definition| app_picture(&apps, &definition))
                                .map(Arc::new)
                                .ok_or(error),
                        })
                        .await;
                    match read {
                        Ok(Ok(site_icon)) => {
                            let response = Response {
                                id,
                                ok: true,
                                error: None,
                                result: Some(response::Result::MacroIcon(MacroIcon {
                                    mime_type: site_icon.mime_type.to_string(),
                                    data: site_icon.data.clone(),
                                })),
                            };
                            let _ = send_response(&out_tx, response).await;
                        }
                        Ok(Err(error)) => {
                            let _ = send_error_response(&out_tx, id, macro_icon_error_spec(&error))
                                .await;
                        }
                        Err(_) => {
                            let _ = send_error_response(
                                &out_tx,
                                id,
                                macro_icon_error_spec(&MacroError::Internal(String::new())),
                            )
                            .await;
                        }
                    }
                });
                Ok(())
            }
            request::Body::SystemPower(power) => {
                if !self.require_scope(id, Scope::SystemPower).await? {
                    return Ok(());
                }
                let Some(action) = PowerAction::from_proto(power.action) else {
                    return self
                        .send_error(id, ErrorSpec::invalid_argument("Invalid power action"))
                        .await;
                };
                let backend = Arc::clone(&self.power);
                let out_tx = self.out_tx.clone();
                tokio::spawn(async move {
                    let result = tokio::task::spawn_blocking(move || backend.perform(action)).await;
                    match result {
                        Ok(Ok(())) => {
                            let response = Response {
                                id,
                                ok: true,
                                error: None,
                                result: Some(response::Result::SystemPowerResult(
                                    SystemPowerResult {
                                        action: action.to_proto(),
                                    },
                                )),
                            };
                            let _ = send_response(&out_tx, response).await;
                        }
                        Ok(Err(error)) => {
                            let _ = send_error_with_message(
                                &out_tx,
                                id,
                                "INTERNAL",
                                &error.to_string(),
                                false,
                            )
                            .await;
                        }
                        Err(_) => {
                            let _ = send_error_with_message(
                                &out_tx,
                                id,
                                "INTERNAL",
                                &PowerError::Unavailable.to_string(),
                                false,
                            )
                            .await;
                        }
                    }
                });
                Ok(())
            }
            request::Body::StartSpeedTest(_) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                if !self.watches.contains_key(&Stream::SpeedTest) {
                    return self
                        .send_error(id, ErrorSpec::invalid_argument("Open the speed test first"))
                        .await;
                }
                self.speed.start();
                self.send_ack(id).await
            }
            request::Body::StopSpeedTest(_) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                self.speed.stop();
                self.send_ack(id).await
            }
            request::Body::MuteMic(mute) => {
                if !self.require_scope(id, Scope::MacrosRun).await? {
                    return Ok(());
                }
                self.mute_mic(id, mute.muted).await
            }
            request::Body::GetMediaArtwork(artwork) => {
                if !self.require_scope(id, Scope::SystemRead).await? {
                    return Ok(());
                }
                if artwork.artwork_id.trim().is_empty() {
                    return self
                        .send_error(id, ErrorSpec::invalid_argument("Invalid artwork id"))
                        .await;
                }
                let media = self.media.clone();
                let out_tx = self.out_tx.clone();
                tokio::spawn(async move {
                    match media.artwork(&artwork.artwork_id).await {
                        Ok(bytes) => {
                            let response = Response {
                                id,
                                ok: true,
                                error: None,
                                result: Some(response::Result::MediaArtwork(bytes.to_proto())),
                            };
                            let _ = send_response(&out_tx, response).await;
                        }
                        Err(error) => {
                            let _ =
                                send_error_response(&out_tx, id, artwork_error_spec(&error)).await;
                        }
                    }
                });
                Ok(())
            }
        }
    }

    async fn handle_watch(&mut self, id: u64, watch: WatchRequest) -> Result<(), RouterError> {
        let Some(stream) = parse_stream(watch.stream) else {
            return self
                .send_error(id, ErrorSpec::invalid_argument("Invalid stream"))
                .await;
        };
        if let Some(required) = scope_for_stream(stream)
            && !self.require_scope(id, required).await?
        {
            return Ok(());
        }
        // The asks show what is said and answered: the chats' right is needed as well.
        if stream == Stream::ChatAsks && !self.require_scope(id, Scope::ChatsRead).await? {
            return Ok(());
        }

        self.send_ack(id).await?;
        if let Some(previous) = self.watches.remove(&stream) {
            let _ = previous.send(());
        }
        let (cancel_tx, cancel_rx) = oneshot::channel();
        self.watches.insert(stream, cancel_tx);
        let out_tx = self.out_tx.clone();
        match stream {
            Stream::Usage => {
                // Release the previous guard before taking a new one so a repeat
                // Watch counts once per connection.
                self.usage_watch = None;
                self.usage_watch = Some(self.usage.watcher_guard());
                let rx = self.usage.subscribe();
                tokio::spawn(forward_usage(rx, cancel_rx, out_tx));
            }
            Stream::System => {
                // Take the new guard before the old one goes, so a repeat Watch
                // never lets the count fall to zero.
                let guard = self.system.watcher_guard();
                self.system_watch = Some(guard);
                let rx = self.system.subscribe();
                tokio::spawn(forward_system(rx, cancel_rx, out_tx));
            }
            Stream::Macros => {
                self.macros_watch = None;
                self.macros_watch = Some(self.macros.watcher_guard());
                let rx = self.macros.subscribe();
                let rights = InfoRights {
                    system: self.has_scope(Scope::SystemRead),
                    usage: self.has_scope(Scope::UsageRead),
                    chats: self.has_scope(Scope::ChatsRead),
                    ..InfoRights::default()
                };
                tokio::spawn(forward_macros(
                    rx,
                    cancel_rx,
                    out_tx,
                    self.levels.clone(),
                    self.infos.clone(),
                    Lists::new(
                        self.alerts.clone(),
                        self.device.clone(),
                        rights,
                        self.macros.clone(),
                    ),
                    Arc::clone(&self.layout),
                    Arc::clone(&self.front_watched),
                ));
            }
            Stream::Media => {
                // Same guard rule as usage: a repeat Watch counts once per connection.
                self.media_watch = None;
                self.media_watch = Some(self.media.watcher_guard());
                let rx = self.media.subscribe();
                tokio::spawn(forward_media(rx, cancel_rx, out_tx));
            }
            Stream::Config => {
                let rx = self.layout.subscribe();
                let changes = self.alerts.changes();
                tokio::spawn(forward_config(
                    rx,
                    changes,
                    self.alerts.clone(),
                    cancel_rx,
                    out_tx,
                ));
            }
            Stream::ChatAsks => {
                let watch = self.asks.watch(&self.device);
                let changes = watch.changes.clone();
                self.asks_watch = Some(watch);
                tokio::spawn(forward_asks(
                    self.asks.clone(),
                    self.device.clone(),
                    changes,
                    cancel_rx,
                    out_tx,
                ));
            }
            Stream::Chats => {
                let watch = self.chats.watch();
                self.chats_task = Some(tokio::spawn(forward_chats(watch, cancel_rx, out_tx)));
            }
            Stream::Alerts => {
                // The new watch counts before the old one is let go, so a repeat Watch counts once.
                let watch = self.alerts.watch(&self.device, self.alert_rights());
                let changes = watch.changes.clone();
                let rights = watch.rights;
                self.alerts_watch = Some(watch);
                tokio::spawn(forward_alerts(
                    self.alerts.clone(),
                    self.device.clone(),
                    rights,
                    changes,
                    cancel_rx,
                    out_tx,
                ));
            }
            Stream::Timers => {
                let changes = self.timers.subscribe();
                tokio::spawn(forward_timers(
                    self.timers.clone(),
                    changes,
                    cancel_rx,
                    out_tx,
                ));
            }
            Stream::MicLevel => {
                // The new watch counts before the old one is let go, so a repeat Watch counts once.
                self.mic_watch = Some(self.mic.watch());
                let rx = self.mic.subscribe();
                tokio::spawn(forward_mic(rx, cancel_rx, out_tx));
            }
            Stream::SpeedTest => {
                self.speed_watch = Some(self.speed.watch());
                let rx = self.speed.subscribe();
                tokio::spawn(forward_speed(rx, cancel_rx, out_tx));
            }
            Stream::Network => {
                self.network_watch = Some(self.network.watch());
                let rx = self.network.subscribe();
                tokio::spawn(forward_network(rx, cancel_rx, out_tx));
            }
            Stream::OnAir => {
                self.on_air_watch = Some(self.on_air.watch());
                let rx = self.on_air.subscribe();
                tokio::spawn(forward_on_air(rx, cancel_rx, out_tx));
            }
            Stream::Voice => {
                let link = self.apps.discord();
                let changes = link.as_ref().map(|link| link.changed());
                tokio::spawn(forward_voice(
                    link,
                    self.alerts.clone(),
                    self.device.clone(),
                    changes,
                    cancel_rx,
                    out_tx,
                ));
            }
            Stream::Front => {
                self.front_watched.store(true, Ordering::Relaxed);
                self.front_watch = Some(self.front.watch());
                tokio::spawn(forward_front(self.front.subscribe(), cancel_rx, out_tx));
            }
            Stream::Unspecified => {}
        }
        Ok(())
    }

    /// Ends the chats stream when it runs, with an empty list sent last. Called when
    /// the connection ends, which is also how a switched-off right takes effect. The
    /// forwarding task has ended before the empty list is sent, so no list of the
    /// chats can come after it; a task that does not end in time is aborted. A phone
    /// that has stopped reading gets no empty list: its connection ends all the same.
    pub async fn end_chats(&mut self) {
        let Some(cancel) = self.watches.remove(&Stream::Chats) else {
            return;
        };
        let _ = cancel.send(());
        if let Some(task) = self.chats_task.take() {
            let abort = task.abort_handle();
            if tokio::time::timeout(CHATS_END_LIMIT, task).await.is_err() {
                abort.abort();
            }
        }
        let empty = event::Body::ChatList(ChatList { chats: Vec::new() });
        let _ = tokio::time::timeout(CHATS_END_LIMIT, send_event(&self.out_tx, empty)).await;
    }

    async fn handle_unwatch(
        &mut self,
        id: u64,
        unwatch: UnwatchRequest,
    ) -> Result<(), RouterError> {
        let Some(stream) = parse_stream(unwatch.stream) else {
            return self
                .send_error(id, ErrorSpec::invalid_argument("Invalid stream"))
                .await;
        };
        if stream == Stream::Front {
            self.front_watched.store(false, Ordering::Relaxed);
            self.front_watch = None;
        }
        if let Some(required) = scope_for_stream(stream)
            && !self.require_scope(id, required).await?
        {
            return Ok(());
        }
        if let Some(cancel) = self.watches.remove(&stream) {
            let _ = cancel.send(());
        }
        if stream == Stream::Usage {
            self.usage_watch = None;
        }
        if stream == Stream::Media {
            self.media_watch = None;
        }
        if stream == Stream::System {
            self.system_watch = None;
        }
        if stream == Stream::Network {
            self.network_watch = None;
        }
        if stream == Stream::Macros {
            self.macros_watch = None;
        }
        if stream == Stream::Alerts {
            self.alerts_watch = None;
        }
        if stream == Stream::ChatAsks {
            self.asks_watch = None;
        }
        if stream == Stream::MicLevel {
            self.mic_watch = None;
        }
        if stream == Stream::SpeedTest {
            self.speed_watch = None;
        }
        if stream == Stream::OnAir {
            self.on_air_watch = None;
        }
        self.send_ack(id).await
    }

    /// Presses the keys of a button that holds them, or keeps them down. With
    /// `again` nothing is pressed: keys that were let go stay up.
    async fn hold_keys(&mut self, macro_id: &str, again: bool) -> Result<(), ErrorSpec> {
        let keys = self.macros.held_keys(macro_id);
        // The button may have been changed or taken away meanwhile.
        if keys.is_err() {
            self.held_keys.remove(macro_id);
        }
        let (modifiers, key) = keys.map_err(|error| macro_error_spec(&error))?;
        if self
            .held_keys
            .get(macro_id)
            .is_some_and(|hold| hold.refresh())
        {
            return Ok(());
        }
        self.held_keys.remove(macro_id);
        if again {
            return Err(ErrorSpec::not_held());
        }
        let hold: Box<dyn Holding> = if self.macros.goes_to_program(macro_id) {
            self.macros
                .hold_in_program(macro_id, self.hold_times)
                .await
                .map_err(|failure| ErrorSpec::press_words(failure.words()))?
        } else {
            Box::new(
                self.input
                    .hold_keys(&modifiers, &key, self.hold_times)
                    .map_err(|_| ErrorSpec::press_failed())?,
            )
        };
        self.held_keys.insert(macro_id.to_string(), hold);
        Ok(())
    }

    /// Holds a talk button: the mic goes to its held state. A hold that is still
    /// there takes only the finger's word, and a hold that has ended is not started
    /// again with `again`.
    async fn hold_talk(&mut self, macro_id: &str, again: bool) -> Result<(), ErrorSpec> {
        let standing = self
            .talk_holds
            .get(macro_id)
            .map(|hold| (hold.refresh(), hold.is_kept()));
        if let Some((true, kept)) = standing {
            // A new press on a kept mic is a tap to close it: the mic goes at once.
            if !again
                && kept
                && let Some(mut hold) = self.talk_holds.remove(macro_id)
            {
                hold.let_go().await;
            }
            return Ok(());
        }
        self.talk_holds.remove(macro_id);
        if again {
            return Err(ErrorSpec::not_held());
        }
        let hold = self
            .macros
            .hold_talk(macro_id, self.hold_times)
            .await
            .map_err(|error| macro_error_spec(&error))?;
        self.talk_holds.insert(macro_id.to_string(), hold);
        Ok(())
    }

    async fn handle_ping(&mut self, id: u64, ping: PingRequest) -> Result<(), RouterError> {
        if !self.has_any_scope() {
            self.log_permission_denied(Scope::Unspecified);
            return self.send_error(id, ErrorSpec::permission_denied()).await;
        }
        let response = Response {
            id,
            ok: true,
            error: None,
            result: Some(response::Result::Pong(Pong {
                client_time_ms: ping.client_time_ms,
                server_time_ms: now_ms(),
            })),
        };
        send_response(&self.out_tx, response).await
    }

    /// The level button `macro_id`, or the error that is sent for the request:
    /// not found, or not a level. None when the error was sent.
    async fn level_button(
        &mut self,
        id: u64,
        macro_id: &str,
    ) -> Result<Option<(String, LevelSpec)>, RouterError> {
        match self.macros.definition(macro_id) {
            None => {
                self.send_error(id, not_found_spec()).await?;
                Ok(None)
            }
            Some(definition) if definition.check_allowed().is_err() => {
                self.send_error(id, macro_error_spec(&MacroError::NotAllowed))
                    .await?;
                Ok(None)
            }
            Some(MacroDefinition {
                kind: MacroKind::Level,
                level: Some(spec),
                id: found,
                ..
            }) => Ok(Some((found, spec))),
            Some(_) => {
                self.send_error(id, ErrorSpec::invalid_argument("Not a level button"))
                    .await?;
                Ok(None)
            }
        }
    }

    /// A tap on an app button, a row of its list, a scene, or a level. The scope is checked by the
    /// caller. The checks read the value as it is now and the question as the person saw it; the
    /// link acts beside the connection's loop.
    async fn app_action(
        &mut self,
        id: u64,
        macro_id: &str,
        act: AppAct,
    ) -> Result<(), RouterError> {
        let Some(definition) = self.macros.definition(macro_id) else {
            return self.send_error(id, not_found_spec()).await;
        };
        if definition.check_allowed().is_err() {
            return self
                .send_error(id, macro_error_spec(&MacroError::NotAllowed))
                .await;
        }
        let Some(spec) = definition.app.clone() else {
            return self
                .send_error(id, ErrorSpec::invalid_argument("Not an app button"))
                .await;
        };
        let connection_on = self.alerts.connections().get(spec.app.connection()).on;
        let link = self.apps.get(spec.app);
        let listed = self.discord_listed(spec.app);
        let value = match (&link, connection_on) {
            (Some(_), true) if !listed => deck_protocol::InfoValue {
                label: NOT_FOR_DEVICE.into(),
                kind: deck_protocol::InfoKind::Old as i32,
                dimmed: true,
                ..Default::default()
            },
            (Some(link), true) => link.value(&spec),
            _ => deck_protocol::InfoValue::default(),
        };
        let refused = match &act {
            AppAct::Run {
                row,
                confirm,
                asked,
                can,
            } => refusal(
                connection_on,
                &value,
                &Tap {
                    row: row.as_deref(),
                    confirm: *confirm,
                    asked,
                    can: *can,
                },
            ),
            AppAct::Choose(_) | AppAct::Level(_) => refusal(
                connection_on,
                &value,
                &Tap {
                    row: None,
                    confirm: false,
                    asked: "",
                    can: 0,
                },
            ),
        };
        let refused = match refused {
            None => None,
            Some(Refusal::Off) => Some(ErrorSpec {
                code: "NOT_READY",
                message: "Off on the PC.",
                retryable: false,
            }),
            Some(Refusal::Gone) => Some(ErrorSpec::invalid_argument("Nothing to run")),
            Some(Refusal::Asks) => Some(ErrorSpec {
                code: "CONFIRM_REQUIRED",
                message: "Confirm it on the device first.",
                retryable: false,
            }),
            Some(Refusal::Changed) => Some(ErrorSpec::invalid_argument(
                "It changed meanwhile. Look again.",
            )),
        };
        if let Some(error) = refused {
            return self.send_error(id, error).await;
        }
        // The one-of-a-few choice names a scene or a device; a level is a sound's or a mic's.
        let act = match act {
            AppAct::Choose(choice) => {
                let scene = (choice as usize)
                    .checked_sub(1)
                    .and_then(|index| spec.targets.get(index));
                match (spec.does, scene) {
                    (Does::Scenes | Does::MicDevice | Does::SoundDevice, Some(scene)) => {
                        AppAct::Run {
                            row: Some(scene.clone()),
                            confirm: false,
                            asked: String::new(),
                            can: 0,
                        }
                    }
                    _ => {
                        return self
                            .send_error(id, ErrorSpec::invalid_argument("Not one of the scenes"))
                            .await;
                    }
                }
            }
            AppAct::Level(value)
                if matches!(spec.does, Does::Sound | Does::MicLevel | Does::SoundLevel)
                    && value.is_finite() =>
            {
                AppAct::Level(value.clamp(0.0, 1.0))
            }
            AppAct::Level(_) => {
                return self
                    .send_error(id, ErrorSpec::invalid_argument("Not a level"))
                    .await;
            }
            run @ AppAct::Run { .. } => run,
        };
        let Some(link) = link else {
            return self
                .send_error(
                    id,
                    ErrorSpec {
                        code: "NOT_READY",
                        message: "Not connected on this PC.",
                        retryable: false,
                    },
                )
                .await;
        };
        let out_tx = self.out_tx.clone();
        tokio::spawn(async move {
            let answer = match act {
                AppAct::Run { row, .. } => link.run(&spec, row.as_deref()).await,
                AppAct::Level(value) => link.set_level(&spec, value).await,
                AppAct::Choose(_) => Err("Not one of the scenes."),
            };
            match answer {
                Ok(()) => {
                    let _ = send_ack(&out_tx, id).await;
                }
                Err(words) => {
                    let _ = send_error_with_message(&out_tx, id, "INTERNAL", words, false).await;
                }
            }
        });
        Ok(())
    }

    /// Opens the page of an info tile on the PC. It needs the run scope and the right of the
    /// tile's kind; a tile with no page says "Nothing to open".
    async fn open_info(&mut self, id: u64, open: OpenInfoRequest) -> Result<(), RouterError> {
        if !self.require_scope(id, Scope::MacrosRun).await? {
            return Ok(());
        }
        let Some(definition) = self.macros.definition(&open.macro_id) else {
            return self.send_error(id, not_found_spec()).await;
        };
        let spec = match (definition.kind, definition.info) {
            (MacroKind::Info, Some(spec)) => spec,
            _ => {
                return self
                    .send_error(id, ErrorSpec::invalid_argument("Not an info tile"))
                    .await;
            }
        };
        if !crate::infos::allowed(spec.shows, self.info_rights()) {
            return self.send_error(id, ErrorSpec::permission_denied()).await;
        }
        let Some(url) = self.infos.page_of(&spec) else {
            return self
                .send_error(id, ErrorSpec::invalid_argument("Nothing to open"))
                .await;
        };
        // One page in two seconds for each device: a turn it does not get opens nothing.
        if !self.infos.open_turn(&self.device) {
            return self.send_ack(id).await;
        }
        // The opener runs beside the connection's loop, as a website button's run does: the
        // answer comes once the opener has handed the page over, and the requests go on meanwhile.
        let actions = self.macros.actions();
        let out_tx = self.out_tx.clone();
        tokio::spawn(async move {
            let answer = if crate::macros::service::open_website(actions.as_ref(), &url).await {
                send_ack(&out_tx, id).await
            } else {
                let failed = ErrorSpec {
                    code: "INTERNAL",
                    message: "The page did not open on this PC.",
                    retryable: true,
                };
                send_error_response(&out_tx, id, failed).await
            };
            let _ = answer;
        });
        Ok(())
    }

    /// Whether the button is an app button (OBS, Docker, Steam).
    fn is_app(&self, macro_id: &str) -> bool {
        self.macros
            .definition(macro_id)
            .is_some_and(|definition| definition.kind == MacroKind::App)
    }

    /// What this connection may see of the info tiles now: its scope rights, and the
    /// connections whose list holds this device while they are on.
    fn info_rights(&self) -> InfoRights {
        let base = InfoRights {
            system: self.has_scope(Scope::SystemRead),
            usage: self.has_scope(Scope::UsageRead),
            chats: self.has_scope(Scope::ChatsRead),
            ..InfoRights::default()
        };
        with_connection_rights(base, &self.alerts.connections(), &self.device)
    }

    async fn set_timer(&mut self, id: u64, set: SetTimerRequest) -> Result<(), RouterError> {
        let length = std::time::Duration::from_millis(set.length_ms);
        match self.timers.set(&set.macro_id, &set.name, length) {
            Ok(()) => self.send_ack(id).await,
            Err(error) => self.send_error(id, timer_error_spec(error)).await,
        }
    }

    /// The button of one of a few `macro_id`, or the error that is sent for the
    /// request: not found, or not one of a few. None when the error was sent.
    async fn few_button(
        &mut self,
        id: u64,
        macro_id: &str,
    ) -> Result<Option<(String, FewSpec)>, RouterError> {
        match self.macros.definition(macro_id) {
            None => {
                self.send_error(id, not_found_spec()).await?;
                Ok(None)
            }
            Some(definition) if definition.check_allowed().is_err() => {
                self.send_error(id, macro_error_spec(&MacroError::NotAllowed))
                    .await?;
                Ok(None)
            }
            Some(MacroDefinition {
                kind: MacroKind::Few,
                few: Some(spec),
                id: found,
                ..
            }) => Ok(Some((found, spec))),
            Some(_) => {
                self.send_error(
                    id,
                    ErrorSpec::invalid_argument("Not a button that picks one of a few"),
                )
                .await?;
                Ok(None)
            }
        }
    }

    async fn answer_level(
        &mut self,
        id: u64,
        answer: Result<(), LevelError>,
    ) -> Result<(), RouterError> {
        match answer {
            Ok(()) => self.send_ack(id).await,
            Err(error) => self.send_error(id, level_error_spec(&error)).await,
        }
    }

    /// Mutes or opens the PC's mic the way the mic button does: only when it is not in the asked
    /// state already, and an error when the PC cannot read or change it.
    /// Whether this device may use the program's buttons: only Discord has a list of devices.
    fn discord_listed(&self, app: AppName) -> bool {
        app != AppName::Discord || self.alerts.connections().sees(DISCORD, &self.device)
    }

    /// Joins the channel the device names by its id, if this device is on Discord's list and the
    /// channel is in the list it was just sent.
    async fn join_voice(&mut self, id: u64, channel: &str) -> Result<(), RouterError> {
        // Before the channel is looked up: with joining off the device was sent no channel.
        if self.discord_listed(AppName::Discord)
            && !discord::may(&self.alerts.connections(), discord::May::Join)
        {
            return self
                .send_error(id, ErrorSpec::press_words(discord::OFF_ON_PC))
                .await;
        }
        let Some(link) = self
            .apps
            .discord()
            .filter(|_| self.discord_listed(AppName::Discord))
        else {
            return self
                .send_error(id, ErrorSpec::press_words(NOT_FOR_DEVICE))
                .await;
        };
        let Some(discord_id) = link.channel_of_wire(channel) else {
            return self
                .send_error(id, ErrorSpec::press_words(discord::CHANNEL_GONE))
                .await;
        };
        match link.join(&discord_id).await {
            Ok(()) => self.send_ack(id).await,
            Err(words) => self.send_error(id, ErrorSpec::press_words(words)).await,
        }
    }

    /// Mutes, deafens, leaves, or brings Discord forward, for a device on Discord's list.
    async fn set_voice(&mut self, id: u64, set: SetVoiceRequest) -> Result<(), RouterError> {
        let Some(link) = self
            .apps
            .discord()
            .filter(|_| self.discord_listed(AppName::Discord))
        else {
            return self
                .send_error(id, ErrorSpec::press_words(NOT_FOR_DEVICE))
                .await;
        };
        let change = if set.muted.is_some() || set.deafened.is_some() || set.leave {
            link.set_voice(set.muted, set.deafened, set.leave).await
        } else {
            Ok(())
        };
        let change =
            change.and_then(|()| link.set_sound(set.mic_level, set.sound_level, set.push_to_talk));
        let result = match change {
            Ok(()) if set.show => link.show().await,
            other => other,
        };
        match result {
            Ok(()) => self.send_ack(id).await,
            Err(words) => self.send_error(id, ErrorSpec::press_words(words)).await,
        }
    }

    /// Sets the volume or the mute for this PC of a person in Discord's channel, for a device on Discord's list.
    async fn set_voice_person(
        &mut self,
        id: u64,
        person: SetVoicePersonRequest,
    ) -> Result<(), RouterError> {
        let Some(link) = self
            .apps
            .discord()
            .filter(|_| self.discord_listed(AppName::Discord))
        else {
            return self
                .send_error(id, ErrorSpec::press_words(NOT_FOR_DEVICE))
                .await;
        };
        match link.set_person(&person.person, person.volume, person.hushed) {
            Ok(()) => self.send_ack(id).await,
            Err(words) => self.send_error(id, ErrorSpec::press_words(words)).await,
        }
    }

    async fn mute_mic(&mut self, id: u64, muted: bool) -> Result<(), RouterError> {
        let Some(probes) = self.macros.state_probes() else {
            return self
                .send_error(id, ErrorSpec::press_words(MIC_NOT_CHANGED))
                .await;
        };
        let now = probes.muted(Side::Mic, None).await;
        let done = match now {
            Some(current) if current == muted => true,
            Some(_) => probes.toggle_mute(Side::Mic, None).await,
            None => false,
        };
        if done {
            self.send_ack(id).await
        } else {
            self.send_error(id, ErrorSpec::press_words(MIC_NOT_CHANGED))
                .await
        }
    }

    async fn require_scope(&mut self, id: u64, scope: Scope) -> Result<bool, RouterError> {
        if self.has_scope(scope) {
            return Ok(true);
        }
        self.log_permission_denied(scope);
        self.send_error(id, ErrorSpec::permission_denied()).await?;
        Ok(false)
    }

    fn has_scope(&self, scope: Scope) -> bool {
        self.scopes.contains(&(scope as i32))
    }

    /// What this connection may see of the alerts.
    fn alert_rights(&self) -> Rights {
        Rights {
            chats: self.has_scope(Scope::ChatsRead),
            buttons: self.has_scope(Scope::MacrosRead),
        }
    }

    fn has_any_scope(&self) -> bool {
        self.scopes
            .iter()
            .any(|&number| number != Scope::Unspecified as i32)
    }

    fn log_permission_denied(&self, scope: Scope) {
        tracing::warn!(scope = ?scope, "permission denied");
    }

    async fn send_ack(&self, id: u64) -> Result<(), RouterError> {
        send_ack(&self.out_tx, id).await
    }

    async fn send_error(&self, id: u64, spec: ErrorSpec) -> Result<(), RouterError> {
        send_error_response(&self.out_tx, id, spec).await
    }
}

/// However a connection ends, the PC must not be left with a button down.
impl Drop for Router {
    fn drop(&mut self) {
        self.release_held_buttons();
        for mut hold in self.talk_holds.drain().map(|(_, hold)| hold) {
            hold.connection_ended();
        }
        self.levels.connection_ended(self.connection);
    }
}

/// Token bucket that limits media control requests on one connection.
struct ControlRateLimiter {
    tokens: f64,
    updated: Instant,
}

impl ControlRateLimiter {
    fn new() -> Self {
        Self {
            tokens: MEDIA_CONTROL_BURST,
            updated: Instant::now(),
        }
    }

    fn allow(&mut self) -> bool {
        let now = Instant::now();
        let elapsed = now.saturating_duration_since(self.updated).as_secs_f64();
        self.updated = now;
        self.tokens = (self.tokens + elapsed * MEDIA_CONTROL_PER_SECOND).min(MEDIA_CONTROL_BURST);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ErrorSpec {
    code: &'static str,
    message: &'static str,
    retryable: bool,
}

impl ErrorSpec {
    fn permission_denied() -> Self {
        Self {
            code: "PERMISSION_DENIED",
            message: "Permission denied",
            retryable: false,
        }
    }

    fn invalid_argument(message: &'static str) -> Self {
        Self {
            code: "INVALID_ARGUMENT",
            message,
            retryable: false,
        }
    }

    fn no_window() -> Self {
        Self {
            code: "INTERNAL",
            message: "The PC cannot show its window.",
            retryable: false,
        }
    }

    fn not_held() -> Self {
        Self {
            code: "NOT_HELD",
            message: "Those keys are not held",
            retryable: false,
        }
    }

    fn press_failed() -> Self {
        Self::press_words("Couldn't press the keys on this PC")
    }

    /// A press that did not happen, in the words the press gives.
    fn press_words(message: &'static str) -> Self {
        Self {
            code: "INTERNAL",
            message,
            retryable: false,
        }
    }

    fn media_rate_limited() -> Self {
        Self {
            code: "RATE_LIMITED",
            message: "Too many media controls. Slow down.",
            retryable: true,
        }
    }
}

/// Fixed phone-facing text for media control failures. Raw backend errors are never echoed.
fn media_error_spec(error: &MediaError) -> ErrorSpec {
    match error {
        MediaError::Unsupported => ErrorSpec {
            code: "INVALID_ARGUMENT",
            message: "This media action is not supported on this PC.",
            retryable: false,
        },
        MediaError::InvalidArgument => ErrorSpec::invalid_argument("Invalid media control."),
        MediaError::NotFound => ErrorSpec {
            code: "NOT_FOUND",
            message: "Media player not found.",
            retryable: false,
        },
        MediaError::Unavailable(_) => ErrorSpec {
            code: "INTERNAL",
            message: "Media is not available right now.",
            retryable: true,
        },
    }
}

fn artwork_error_spec(error: &MediaError) -> ErrorSpec {
    match error {
        MediaError::NotFound => ErrorSpec {
            code: "NOT_FOUND",
            message: "Artwork not found.",
            retryable: false,
        },
        _ => ErrorSpec {
            code: "INTERNAL",
            message: "Artwork is not available right now.",
            retryable: true,
        },
    }
}

fn macro_icon_error_spec(error: &MacroError) -> ErrorSpec {
    match error {
        MacroError::NotFound(_) => ErrorSpec {
            code: "NOT_FOUND",
            message: "Icon not found.",
            retryable: false,
        },
        _ => ErrorSpec {
            code: "INTERNAL",
            message: "Icon is not available right now.",
            retryable: true,
        },
    }
}

fn usage_error_spec(error: &UsageError) -> ErrorSpec {
    match error {
        UsageError::ProviderNotFound(_) => ErrorSpec {
            code: "NOT_FOUND",
            message: "Provider not found",
            retryable: false,
        },
        UsageError::RateLimited { .. } => ErrorSpec {
            code: "RATE_LIMITED",
            message: "Refresh rate limited; try again shortly",
            retryable: true,
        },
        UsageError::FetchFailed(_) => ErrorSpec {
            code: "INTERNAL",
            message: "Provider refresh failed",
            retryable: true,
        },
        UsageError::Internal(_) => ErrorSpec {
            code: "INTERNAL",
            message: "Internal error",
            retryable: false,
        },
    }
}

fn not_found_spec() -> ErrorSpec {
    ErrorSpec {
        code: "NOT_FOUND",
        message: "Macro not found",
        retryable: false,
    }
}

fn level_error_spec(error: &LevelError) -> ErrorSpec {
    match error {
        LevelError::Invalid(message) => ErrorSpec::invalid_argument(message),
        LevelError::NotPlaying => ErrorSpec {
            code: "NOT_PLAYING",
            message: "Not playing",
            retryable: false,
        },
        LevelError::Failed => ErrorSpec {
            code: "INTERNAL",
            message: "Couldn't change the level on this PC",
            retryable: true,
        },
        LevelError::NotAllowed => ErrorSpec {
            code: "NOT_ALLOWED",
            message: "Not allowed yet. Allow it on the PC.",
            retryable: false,
        },
        // The output is not listed, or its port is not available: nothing was set.
        LevelError::NotThere => ErrorSpec {
            code: "NOT_THERE",
            message: "Not connected",
            retryable: false,
        },
    }
}

/// Sends the answer to a level request that was spawned off the connection.
async fn send_level_answer(
    out_tx: &mpsc::Sender<Message>,
    id: u64,
    answer: Result<(), LevelError>,
) -> Result<(), RouterError> {
    match answer {
        Ok(()) => send_ack(out_tx, id).await,
        Err(error) => send_error_response(out_tx, id, level_error_spec(&error)).await,
    }
}

fn macro_error_spec(error: &MacroError) -> ErrorSpec {
    match error {
        MacroError::NotFound(_) => ErrorSpec {
            code: "NOT_FOUND",
            message: "Macro not found",
            retryable: false,
        },
        MacroError::ConfirmRequired => ErrorSpec {
            code: "CONFIRM_REQUIRED",
            message: "Macro requires confirmation",
            retryable: false,
        },
        MacroError::Busy => ErrorSpec {
            code: "BUSY",
            message: "Macro is busy",
            retryable: true,
        },
        MacroError::NotReady(_) => ErrorSpec {
            code: "NOT_READY",
            message: "Not ready",
            retryable: false,
        },
        MacroError::InvalidStep(_) => ErrorSpec {
            code: "INVALID_ARGUMENT",
            message: "Not a step of this button.",
            retryable: false,
        },
        MacroError::NotAllowed => ErrorSpec {
            code: "NOT_ALLOWED",
            message: "Not allowed yet. Allow it on the PC.",
            retryable: false,
        },
        MacroError::Internal(_) | MacroError::InvalidConfig(_) => ErrorSpec {
            code: "INTERNAL",
            message: "Internal error",
            retryable: false,
        },
    }
}

fn parse_stream(number: i32) -> Option<Stream> {
    match Stream::try_from(number) {
        Ok(Stream::Usage) => Some(Stream::Usage),
        Ok(Stream::System) => Some(Stream::System),
        Ok(Stream::Macros) => Some(Stream::Macros),
        Ok(Stream::Media) => Some(Stream::Media),
        Ok(Stream::Config) => Some(Stream::Config),
        Ok(Stream::Chats) => Some(Stream::Chats),
        Ok(Stream::Timers) => Some(Stream::Timers),
        Ok(Stream::Alerts) => Some(Stream::Alerts),
        Ok(Stream::ChatAsks) => Some(Stream::ChatAsks),
        Ok(Stream::MicLevel) => Some(Stream::MicLevel),
        Ok(Stream::SpeedTest) => Some(Stream::SpeedTest),
        Ok(Stream::OnAir) => Some(Stream::OnAir),
        Ok(Stream::Network) => Some(Stream::Network),
        Ok(Stream::Voice) => Some(Stream::Voice),
        Ok(Stream::Front) => Some(Stream::Front),
        _ => None,
    }
}

/// The scope a stream needs. `None` for streams that carry no secrets.
fn scope_for_stream(stream: Stream) -> Option<Scope> {
    match stream {
        Stream::Usage => Some(Scope::UsageRead),
        Stream::System => Some(Scope::SystemRead),
        Stream::Macros => Some(Scope::MacrosRead),
        Stream::Media => Some(Scope::SystemRead),
        Stream::Config => None,
        Stream::Chats => Some(Scope::ChatsRead),
        Stream::Timers => Some(Scope::MacrosRead),
        // Every device may watch: the list it gets is what its rights allow.
        Stream::Alerts => None,
        Stream::ChatAsks => Some(Scope::ChatsAnswer),
        Stream::MicLevel => Some(Scope::MacrosRead),
        Stream::SpeedTest | Stream::OnAir | Stream::Network => Some(Scope::SystemRead),
        Stream::Voice => Some(Scope::MacrosRead),
        Stream::Front => Some(Scope::MacrosRead),
        Stream::Unspecified => Some(Scope::Unspecified),
    }
}

async fn send_ack(out_tx: &mpsc::Sender<Message>, id: u64) -> Result<(), RouterError> {
    let response = Response {
        id,
        ok: true,
        error: None,
        result: Some(response::Result::Ack(Ack {})),
    };
    send_response(out_tx, response).await
}

async fn send_error_response(
    out_tx: &mpsc::Sender<Message>,
    id: u64,
    spec: ErrorSpec,
) -> Result<(), RouterError> {
    send_error_with_message(out_tx, id, spec.code, spec.message, spec.retryable).await
}

async fn send_error_with_message(
    out_tx: &mpsc::Sender<Message>,
    id: u64,
    code: &str,
    message: &str,
    retryable: bool,
) -> Result<(), RouterError> {
    let response = Response {
        id,
        ok: false,
        error: Some(ProtocolError {
            code: code.to_string(),
            message: message.to_string(),
            retryable,
        }),
        result: None,
    };
    send_response(out_tx, response).await
}

/// Text for a `RATE_LIMITED` refresh error. The phone reads the wait from it.
fn rate_limited_message(retry_after_secs: u64) -> String {
    format!("Refresh rate limited; try again in {retry_after_secs}s.")
}

async fn send_response(
    out_tx: &mpsc::Sender<Message>,
    response: Response,
) -> Result<(), RouterError> {
    let envelope = Envelope {
        protocol_version: deck_protocol::PROTOCOL_VERSION,
        body: Some(envelope::Body::Response(response)),
    };
    out_tx
        .send(encode_message(&envelope))
        .await
        .map_err(|_| RouterError::Protocol("connection writer stopped"))
}

async fn send_event(out_tx: &mpsc::Sender<Message>, body: event::Body) -> Result<(), ()> {
    let envelope = Envelope {
        protocol_version: deck_protocol::PROTOCOL_VERSION,
        body: Some(envelope::Body::Event(Event { body: Some(body) })),
    };
    out_tx.send(encode_message(&envelope)).await.map_err(|_| ())
}

async fn forward_usage(
    mut rx: watch::Receiver<UsageSnapshot>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    let initial = rx.borrow_and_update().clone();
    if send_event(&out_tx, event::Body::Usage(initial))
        .await
        .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
                let snapshot = rx.borrow_and_update().clone();
                if send_event(&out_tx, event::Body::Usage(snapshot)).await.is_err() {
                    return;
                }
            }
        }
    }
}

/// The deck that follows the program in front: sent at once, then on each change the front service
/// tells. Both fields empty when no deck does; nothing while the service has not looked yet.
async fn forward_front(
    mut rx: watch::Receiver<Option<follow::Front>>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    let mut last: Option<FrontDeck> = None;
    loop {
        let state = match rx.borrow_and_update().clone() {
            // DrawerDeck's own window in front is no change: the deck stays where it is.
            None | Some(follow::Front::Own) => None,
            Some(follow::Front::Followed(found)) => Some(FrontDeck {
                deck: found.deck,
                program: found.program,
            }),
            Some(follow::Front::Other) => Some(FrontDeck::default()),
        };
        if let Some(front) = state
            && last.as_ref() != Some(&front)
        {
            if send_event(&out_tx, event::Body::Front(front.clone()))
                .await
                .is_err()
            {
                return;
            }
            last = Some(front);
        }
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
            }
        }
    }
}

async fn forward_system(
    mut rx: watch::Receiver<Option<SystemSnapshot>>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    let initial = rx.borrow_and_update().clone();
    if let Some(snapshot) = initial
        && send_event(&out_tx, event::Body::System(snapshot))
            .await
            .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
                let latest = rx.borrow_and_update().clone();
                let Some(snapshot) = latest else {
                    continue;
                };
                if send_event(&out_tx, event::Body::System(snapshot)).await.is_err() {
                    return;
                }
            }
        }
    }
}

/// What a phone is told about each run: its state and error, never the text the program printed.
/// The PC window reads that text from the macro service itself.
/// The picture of an allowed app button of a game: its program's picture, read by the link.
fn app_picture(apps: &AppLinks, definition: &MacroDefinition) -> Option<SiteIcon> {
    let spec = definition.app.as_ref()?;
    if !definition.allowed || spec.does != Does::Play {
        return None;
    }
    let data = apps.get(spec.app)?.picture(&spec.target)?;
    let mime_type = sniff_icon_mime(&data)?;
    Some(SiteIcon { mime_type, data })
}

fn without_run_output(mut list: MacroList) -> MacroList {
    for run in &mut list.runs {
        run.output_tail.clear();
    }
    list
}

/// Sends the buttons at once when they change, with the last known states of the
/// level buttons. The levels are read by the level service, while this forwarder
/// watches; a new reading makes a new list, so a slow sound tool never holds up a
/// change of a button.
#[allow(clippy::too_many_arguments)]
async fn forward_macros(
    mut rx: watch::Receiver<MacroList>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
    levels: LevelService,
    infos: InfoService,
    mut lists: Lists,
    layout: Arc<LayoutStore>,
    front_watched: Arc<AtomicBool>,
) {
    let mut watch = levels.watch();
    let mut info_watch = infos.watch();
    let mut catalog = without_run_output(rx.borrow_and_update().clone());
    let mut sent: Option<MacroList> = None;
    // A switch of a connection's list counts within this, even when nothing else changes.
    let mut recheck = tokio::time::interval(LISTS_EVERY);
    let mut rights = lists.rights();
    // The Discord buttons this device may not see, as the last list was built with them.
    let mut hidden: BTreeSet<String> = BTreeSet::new();
    let mut dirty = true;
    let mut shown_programs: Vec<DeckProgram> = Vec::new();
    loop {
        if dirty {
            dirty = false;
            // Read each time the list is built, so that a switch counts before a new value
            // can go out, not only at the next recheck.
            rights = lists.rights();
            lists.hold(&catalog);
            hidden = lists.hidden();
            let mut list = with_info_states(
                with_level_states(&catalog, &watch.states.borrow()),
                &info_watch.states.borrow(),
                rights,
                &hidden,
            );
            list.deck_programs = deck_programs_for(&layout, &front_watched);
            shown_programs = list.deck_programs.clone();
            if sent.as_ref() != Some(&list) {
                if send_event(&out_tx, event::Body::MacroList(list.clone()))
                    .await
                    .is_err()
                {
                    return;
                }
                sent = Some(list);
            }
        }
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
                catalog = without_run_output(rx.borrow_and_update().clone());
                dirty = true;
            }
            changed = watch.states.changed() => {
                if changed.is_err() {
                    return;
                }
                dirty = true;
            }
            changed = info_watch.states.changed() => {
                if changed.is_err() {
                    return;
                }
                dirty = true;
            }
            _ = recheck.tick() => {
                // Nothing is built again unless what the device may see has changed.
                let now = lists.rights();
                if now != rights {
                    rights = now;
                    dirty = true;
                }
                // A device put on or off Discord's list changes its Discord buttons.
                if lists.hidden() != hidden {
                    dirty = true;
                }
                // A deck that follows a program is changed in the window: the list goes out again.
                if deck_programs_for(&layout, &front_watched) != shown_programs {
                    dirty = true;
                }
            }
        }
    }
}

/// The decks that follow a program, for a connection that watches the front stream; none otherwise.
fn deck_programs_for(layout: &LayoutStore, front_watched: &AtomicBool) -> Vec<DeckProgram> {
    if front_watched.load(Ordering::Relaxed) {
        layout.follows()
    } else {
        Vec::new()
    }
}

/// How often the lists of the connections are looked at again, for a switch made in the window.
const LISTS_EVERY: Duration = Duration::from_secs(1);

/// A device's places in the connections, for one watch of its buttons. While its catalog
/// has a tile of GitHub's kind or the calendar's, the device counts as watching that
/// connection (`watch_tiles`). What it may see of GitHub and the calendar is read from the
/// lists each time, so that a switch counts at once.
struct Lists {
    alerts: AlertService,
    device: String,
    macros: MacroService,
    /// What the device may see of the sources that do not depend on a list.
    base: InfoRights,
    github: Option<TilesWatch>,
    calendar: Option<TilesWatch>,
    /// The ids of the Discord app buttons in the catalogue as last built.
    discord: BTreeSet<String>,
}

impl Lists {
    fn new(alerts: AlertService, device: String, base: InfoRights, macros: MacroService) -> Self {
        Self {
            alerts,
            device,
            macros,
            base,
            github: None,
            calendar: None,
            discord: BTreeSet::new(),
        }
    }

    /// The Discord buttons this device may not see: none while it is on Discord's list.
    fn hidden(&self) -> BTreeSet<String> {
        if self.alerts.connections().sees(DISCORD, &self.device) {
            BTreeSet::new()
        } else {
            self.discord.clone()
        }
    }

    /// What the device may see now: GitHub's tiles while GitHub is on and the device is in
    /// its list, the calendar's the same way.
    fn rights(&self) -> InfoRights {
        with_connection_rights(self.base, &self.alerts.connections(), &self.device)
    }

    /// Holds the watches the catalog asks for; a watch no longer asked for is let go.
    fn hold(&mut self, catalog: &MacroList) {
        let has = |kinds: &[&str]| {
            catalog
                .macros
                .iter()
                .any(|button| kinds.contains(&button.info_of.as_str()))
        };
        let (alerts, device) = (&self.alerts, self.device.as_str());
        self.github = has(&["reviews", "build", "pulls", "release", "workflow", "inbox"])
            .then(|| alerts.watch_tiles(GITHUB, device));
        self.calendar = has(&["meeting", "today"]).then(|| alerts.watch_tiles(CALENDAR, device));
        let macros = &self.macros;
        self.discord = catalog
            .macros
            .iter()
            .filter(|button| button.acts)
            .filter(|button| {
                macros
                    .definition(&button.id)
                    .and_then(|definition| definition.app)
                    .is_some_and(|spec| spec.app == AppName::Discord)
            })
            .map(|button| button.id.clone())
            .collect();
    }
}

/// `base` with the connections' rights added: GitHub, the calendar and the own scripts are
/// seen while each one is on and this device is in its list.
fn with_connection_rights(base: InfoRights, connections: &Connections, device: &str) -> InfoRights {
    InfoRights {
        github: connections.sees(GITHUB, device),
        calendar: connections.sees(CALENDAR, device),
        scripts: connections.sees(SCRIPTS, device),
        ..base
    }
}

/// The catalog with the states of its level buttons as last read. A state of a
/// button that is no longer in the catalog is left out.
fn with_level_states(catalog: &MacroList, readings: &[deck_protocol::MacroState]) -> MacroList {
    let mut list = catalog.clone();
    list.states.extend(
        readings
            .iter()
            .filter(|state| catalog.macros.iter().any(|m| m.id == state.macro_id))
            .cloned(),
    );
    list
}

/// The catalog with the values of its info tiles as last made, each one as this
/// connection may see it (see `infos::for_device`): a device without the right learns that
/// it is off even while nothing was read. A tile no longer in the catalog is left out.
fn with_info_states(
    mut list: MacroList,
    readings: &[deck_protocol::MacroState],
    rights: InfoRights,
    hidden: &BTreeSet<String>,
) -> MacroList {
    let shown: Vec<deck_protocol::MacroState> = list
        .macros
        .iter()
        .filter(|button| !button.info_of.is_empty() || button.acts)
        .filter_map(|button| {
            let reading = readings.iter().find(|state| state.macro_id == button.id);
            // An app button's state goes whole (its scene, its level); its connection is checked
            // by the info service. A Discord button a device is not listed for shows only "off".
            if button.acts {
                if hidden.contains(&button.id) {
                    return Some(deck_protocol::MacroState {
                        macro_id: button.id.clone(),
                        info: Some(crate::infos::off_on_device()),
                        ..Default::default()
                    });
                }
                return reading.cloned();
            }
            let value = reading.and_then(|state| state.info.clone());
            let info = crate::infos::for_device(&button.info_of, value, rights)?;
            Some(deck_protocol::MacroState {
                macro_id: button.id.clone(),
                info: Some(info),
                ..Default::default()
            })
        })
        .collect();
    list.states.extend(shown);
    list
}

/// Sends the asks this device is shown, as they are now, and again each time they change.
async fn forward_asks(
    asks: AskService,
    device: String,
    mut changes: watch::Receiver<u64>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    let mut sent: Option<Vec<OwnedView>> = None;
    loop {
        changes.borrow_and_update();
        // The device is shown the asks that wait now, as its list is sent.
        asks.admit(&device);
        let current = asks.view(&device);
        if sent.as_ref() != Some(&current) {
            let list = wire::chat_ask_list(&current);
            if send_event(&out_tx, event::Body::ChatAsks(list))
                .await
                .is_err()
            {
                return;
            }
            sent = Some(current);
        }
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = changes.changed() => {
                if changed.is_err() {
                    return;
                }
            }
        }
    }
}

/// Sends the alerts this device may see, as they are now, and again each time they change.
async fn forward_alerts(
    alerts: AlertService,
    device: String,
    rights: Rights,
    mut changes: watch::Receiver<u64>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    // The list is sent when what this device sees changes, not at each change of the PC's list.
    let mut sent: Option<Vec<ShownAlert>> = None;
    loop {
        changes.borrow_and_update();
        let current = alerts.visible(&device, rights);
        if sent.as_ref() != Some(&current) {
            let list = alert_list(&current);
            if send_event(&out_tx, event::Body::AlertList(list))
                .await
                .is_err()
            {
                return;
            }
            sent = Some(current);
        }
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = changes.changed() => {
                if changed.is_err() {
                    return;
                }
            }
        }
    }
}

/// The alerts as a device gets them: the fields of an alert and nothing more.
fn alert_list(alerts: &[ShownAlert]) -> AlertList {
    AlertList {
        alerts: alerts
            .iter()
            .map(|alert| Alert {
                id: alert.id,
                source: alert.source.clone(),
                what: alert.what.word().to_string(),
                name: alert.name.clone(),
                needs_you: alert.needs_you(),
                since_ms: alert.since_ms,
                at_ms: alert.at_ms,
            })
            .collect(),
    }
}

/// Sends the timers as they are now, and again each time they change. The time left is
/// counted when each list is sent, so nothing is sent each second.
/// The shortest time between two levels sent to a device.
const MIC_INTERVAL: Duration = Duration::from_millis(100);

/// The mic level as it is now, then each change, at most every 100 ms.
/// Forwards the network's readings as they change, the current one at once when there is one.
async fn forward_network(
    mut rx: watch::Receiver<Option<NetworkReading>>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    loop {
        let latest = *rx.borrow_and_update();
        if let Some(reading) = latest
            && send_event(&out_tx, event::Body::Network(reading))
                .await
                .is_err()
        {
            return;
        }
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
            }
        }
    }
}

/// Forwards the Discord voice to a device on Discord's list: at each change, and once an empty
/// one when the device is taken off the list. The device holds the link's watch while it is on
/// the list, so the link runs for it; a device added later gets live data at once.
async fn forward_voice(
    link: Option<Arc<DiscordLink>>,
    alerts: AlertService,
    device: String,
    changes: Option<watch::Receiver<u64>>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    let mut changes = changes;
    let mut watch: Option<crate::watchers::WatcherGuard> = None;
    let mut sent: Option<deck_protocol::Voice> = None;
    let mut look = tokio::time::interval(LISTS_EVERY);
    look.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        let listed = alerts.connections().sees(DISCORD, &device);
        let voice = match link.as_ref().filter(|_| listed) {
            Some(link) => {
                if watch.is_none() {
                    watch = Some(link.watch());
                }
                link.voice_for_device()
            }
            None => {
                watch = None;
                deck_protocol::Voice::default()
            }
        };
        if sent.as_ref() != Some(&voice) {
            if send_event(&out_tx, event::Body::Voice(voice.clone()))
                .await
                .is_err()
            {
                return;
            }
            sent = Some(voice);
        }
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            _ = look.tick() => {}
            changed = async {
                match changes.as_mut() {
                    Some(rx) => rx.changed().await.map_err(|_| ()),
                    None => std::future::pending().await,
                }
            } => {
                if changed.is_err() {
                    return;
                }
            }
        }
    }
}

/// Forwards the On air states as they change: the service reads the PC at most every two seconds.
async fn forward_on_air(
    mut rx: watch::Receiver<OnAir>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    loop {
        let state = rx.borrow_and_update().clone();
        if send_event(&out_tx, event::Body::OnAir(state))
            .await
            .is_err()
        {
            return;
        }
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
            }
        }
    }
}

/// Forwards the speed test's states as they change: the service keeps the rate of the progress.
async fn forward_speed(
    mut rx: watch::Receiver<SpeedTest>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    loop {
        let state = rx.borrow_and_update().clone();
        if send_event(&out_tx, event::Body::SpeedTest(state))
            .await
            .is_err()
        {
            return;
        }
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
            }
        }
    }
}

async fn forward_mic(
    mut rx: watch::Receiver<Option<f64>>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    loop {
        let level = *rx.borrow_and_update();
        let body = event::Body::MicLevel(MicLevel { level });
        if send_event(&out_tx, body).await.is_err() {
            return;
        }
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
            }
        }
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            _ = tokio::time::sleep(MIC_INTERVAL) => {}
        }
    }
}

async fn forward_timers(
    timers: TimerService,
    mut changes: watch::Receiver<u64>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    loop {
        changes.borrow_and_update();
        let list = event::Body::TimerList(timer_list(&timers.views()));
        if send_event(&out_tx, list).await.is_err() {
            return;
        }
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = changes.changed() => {
                if changed.is_err() {
                    return;
                }
            }
        }
    }
}

/// The timers as a device gets them: the fields of a timer and nothing more.
fn timer_list(views: &[View]) -> TimerList {
    TimerList {
        timers: views
            .iter()
            .map(|view| Timer {
                macro_id: view.id.clone(),
                name: view.name.clone(),
                state: match view.phase {
                    Phase::Resting => TimerState::Resting,
                    Phase::Running => TimerState::Running,
                    Phase::Up => TimerState::Up,
                } as i32,
                length_ms: millis(view.length),
                left_ms: millis(view.left),
            })
            .collect(),
    }
}

fn millis(duration: std::time::Duration) -> u64 {
    duration.as_millis().min(u64::MAX as u128) as u64
}

fn timer_error_spec(error: TimerError) -> ErrorSpec {
    match error {
        TimerError::NotFound => not_found_spec(),
        TimerError::NotATimer => ErrorSpec::invalid_argument("Not a timer tile"),
        TimerError::Length => ErrorSpec::invalid_argument("A timer runs from 1 second to 24 hours"),
    }
}

/// Sends the AI chats each time the list changes, starting with the list as it is
/// now (an empty one when nothing is shown yet).
async fn forward_chats(
    mut watch: ChatWatch,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    let mut sent: Option<Vec<ChatView>> = None;
    loop {
        let current = watch.views.borrow_and_update().clone();
        if sent.as_ref() != Some(&current) {
            let list = event::Body::ChatList(chat_list(&current));
            if send_event(&out_tx, list).await.is_err() {
                return;
            }
            sent = Some(current);
        }
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = watch.views.changed() => {
                if changed.is_err() {
                    return;
                }
            }
        }
    }
}

/// The list as a device gets it: the four fields of a chat and nothing more.
fn chat_list(views: &[ChatView]) -> ChatList {
    ChatList {
        chats: views
            .iter()
            .map(|view| Chat {
                id: view.id,
                program: view.program.to_string(),
                title: view.title.clone(),
                state: view.state as i32,
                since_ms: view.since_ms,
            })
            .collect(),
    }
}

/// How often the AI programs found on this PC are looked for again.
const CHAT_PROGRAMS_EVERY: Duration = Duration::from_secs(30);

/// The layout, with the AI programs found on this PC and whether each is on. Sent again when
/// the layout, a switch or the programs found change.
async fn forward_config(
    mut rx: watch::Receiver<HostConfig>,
    mut changes: watch::Receiver<u64>,
    alerts: AlertService,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    let mut every = tokio::time::interval(CHAT_PROGRAMS_EVERY);
    let mut sent: Option<HostConfig> = None;
    loop {
        let mut config = rx.borrow_and_update().clone();
        let service = alerts.clone();
        // The programs are looked for on the disk, so not on the async threads.
        config.chat_programs = tokio::task::spawn_blocking(move || service.chat_programs())
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|(name, on)| ChatProgram {
                name: name.to_string(),
                on,
            })
            .collect();
        if sent.as_ref() != Some(&config) {
            if send_event(&out_tx, event::Body::HostConfig(config.clone()))
                .await
                .is_err()
            {
                return;
            }
            sent = Some(config);
        }
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            changed = changes.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            _ = every.tick() => {}
        }
    }
}

async fn forward_media(
    mut rx: watch::Receiver<Option<MediaSnapshotData>>,
    mut cancel: oneshot::Receiver<()>,
    out_tx: mpsc::Sender<Message>,
) {
    let initial = rx.borrow_and_update().clone();
    if let Some(snapshot) = initial
        && send_event(&out_tx, event::Body::Media(snapshot.to_proto()))
            .await
            .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            biased;
            _ = &mut cancel => return,
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
                let latest = rx.borrow_and_update().clone();
                let Some(snapshot) = latest else {
                    continue;
                };
                if send_event(&out_tx, event::Body::Media(snapshot.to_proto())).await.is_err() {
                    return;
                }
            }
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

#[cfg(test)]
#[path = "router_tests.rs"]
mod router_tests;
