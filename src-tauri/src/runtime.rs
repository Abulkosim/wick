use crate::{
    core::{
        activity,
        agents::{self, Hold},
        assertion::{self, Assertion, Kind},
        display,
        history::{self, Day, History, Tracker},
        lid, lock,
        others::{self, Other},
        power::{self, Power},
        processes,
        session::{Request, Session},
        settings::{Settings, Theme},
        store::{self, StoredState},
        triggers::{self, Trigger, TriggerKind},
    },
    tray,
};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

const TICK: Duration = Duration::from_secs(5);
const IDLE_TICK: Duration = Duration::from_secs(60);
const SAVE_HISTORY_EVERY_MS: i64 = 60_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub revision: u64,
    pub session: Session,
    pub settings: Settings,
    pub error: Option<String>,
    /// Why Wick last stopped on its own, until the next start.
    pub notice: Option<String>,
    pub power: Power,
    /// The screen is locked and Wick has let go until it unlocks.
    pub paused_by_lock: bool,
    /// Whether closing the lid would sleep the Mac; `None` without a lid.
    pub lid_sleeps: Option<bool>,
    pub triggers: Vec<Trigger>,
    /// Ids of enabled triggers whose app or process is running now.
    pub running: Vec<String>,
    /// The running app or process keeping the Mac awake while no session is on.
    pub held_by: Option<String>,
    /// Whether `held_by` names working agents rather than a trigger.
    pub held_by_agents: bool,
    /// A running trigger the owner stopped; it counts again once it quits.
    pub paused_by: Option<String>,
    /// Other processes keeping the Mac awake right now.
    pub others: Vec<Other>,
    /// Set when the settings file can't be read. Saving stays off until the owner resets it.
    pub recovery: Option<String>,
    pub recovered: Vec<String>,
    /// Minutes Wick kept the Mac awake on each of the last seven days, today last.
    pub history: Vec<Day>,
    /// Coding agents and scripts that told Wick they're working or waiting.
    pub agents: Vec<agents::View>,
}

#[derive(Default)]
struct Inner {
    view: AppState,
    assertion: Option<Assertion>,
    held_for: Option<(Kind, Session, Option<String>)>,
    store_path: Option<PathBuf>,
    /// Ids of triggers ignored until they stop matching.
    paused: Vec<String>,
    /// The trigger holding the Mac awake right now.
    held_id: Option<String>,
    last_update_check_at: Option<String>,
    history: History,
    history_path: Option<PathBuf>,
    tracker: Tracker,
    history_saved_at: i64,
    history_dirty: bool,
    /// When the held assertion's own timeout fires, on the monotonic clock.
    held_until: Option<u64>,
    /// Agent holds as last read from `agents_dir`.
    holds: Vec<Hold>,
    agents_dir: Option<PathBuf>,
    #[cfg(test)]
    refuse_assertions: bool,
}

#[derive(Default)]
pub struct Runtime {
    inner: Mutex<Inner>,
    wake: Notify,
    pub update_wake: Notify,
    keep_on_exit: std::sync::atomic::AtomicBool,
    activity: Mutex<activity::Monitor>,
}

/// Local weekday (0 = Monday) and minutes past midnight, for schedules.
fn local_clock() -> (u8, u32) {
    use chrono::{Datelike, Timelike};
    let now = chrono::Local::now();
    (
        now.weekday().num_days_from_monday() as u8,
        now.hour() * 60 + now.minute(),
    )
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn assertion_name(session: &Session, held_by: Option<&str>) -> String {
    if let (false, Some(name)) = (session.is_on(), held_by) {
        return format!("Wick: awake while {name}");
    }
    match session.ends_at() {
        Some(ends_at) => {
            let time = chrono::DateTime::from_timestamp_millis(ends_at)
                .map(|time| {
                    time.with_timezone(&chrono::Local)
                        .format("%H:%M")
                        .to_string()
                })
                .unwrap_or_default();
            format!("Wick: awake until {time}")
        }
        None => "Wick: awake until stopped".into(),
    }
}

const TIMEOUT_MARGIN: Duration = Duration::from_secs(2);

/// macOS times an assertion out on its own clock, while sessions end by the wall clock. When the
/// two disagree by more than half a minute (the clock was set, or the Mac slept), the assertion
/// is made again with the right timeout.
fn timeout_drifted(remaining_ms: Option<i64>, held_until: Option<u64>, monotonic: u64) -> bool {
    let (Some(remaining), Some(until)) = (remaining_ms, held_until) else {
        return false;
    };
    let expected = until as i64 - monotonic as i64 - TIMEOUT_MARGIN.as_millis() as i64;
    (remaining.max(0) - expected).abs() > 30_000
}

impl Inner {
    /// Hold exactly the assertion the session needs. A replacement is created before the
    /// old one drops, so the Mac is never briefly allowed to sleep.
    fn reconcile(&mut self, now: i64) -> Result<(), String> {
        let session = self.view.session;
        let held_by = (!session.is_on())
            .then(|| self.view.held_by.clone())
            .flatten();
        if self.view.paused_by_lock || (!session.is_on() && held_by.is_none()) {
            self.assertion = None;
            self.held_for = None;
            self.held_until = None;
            return Ok(());
        }
        let kind = if self.view.settings.keep_display_on {
            Kind::Display
        } else {
            Kind::System
        };
        let key = (kind, session, held_by);
        let remaining = session.remaining_ms(now);
        let monotonic = history::monotonic_ms();
        let drifted =
            cfg!(target_os = "macos") && timeout_drifted(remaining, self.held_until, monotonic);
        if self.assertion.is_some() && self.held_for.as_ref() == Some(&key) && !drifted {
            return Ok(());
        }
        let timeout = remaining.map(|ms| Duration::from_millis(ms.max(0) as u64) + TIMEOUT_MARGIN);
        #[cfg(test)]
        if self.refuse_assertions {
            return Err("The assertion was refused.".into());
        }
        let next = assertion::create(kind, &assertion_name(&session, key.2.as_deref()), timeout)?;
        self.assertion = Some(next);
        self.held_for = Some(key);
        self.held_until = timeout.map(|timeout| monotonic + timeout.as_millis() as u64);
        Ok(())
    }

    /// Decides which trigger holds the Mac, from the current list and pause state, so a
    /// Resume or Stop that lands mid-tick isn't overwritten.
    /// Working agent holds count like a trigger, after the triggers themselves.
    fn evaluate_triggers(&mut self, context: &triggers::Context, power: &Power) {
        let active = triggers::active(&self.view.triggers, context);
        let working: Vec<&Hold> = self.holds.iter().filter(|hold| hold.is_working()).collect();
        self.paused.retain(|id| {
            active.iter().any(|trigger| &trigger.id == id)
                || working.iter().any(|hold| &agents::pause_key(hold) == id)
        });
        let allowed = power::stop_reason(power, &self.view.settings.guard()).is_none();
        let holder = active
            .iter()
            .find(|trigger| allowed && !self.paused.contains(&trigger.id));
        let enabled = self.view.settings.agents.enabled;
        let (paused, free): (Vec<&Hold>, Vec<&Hold>) = working
            .iter()
            .partition(|hold| self.paused.contains(&agents::pause_key(hold)));
        let agents_hold = (holder.is_none() && allowed && enabled)
            .then(|| agents::phrase(&free))
            .flatten();
        self.held_id = holder
            .map(|trigger| trigger.id.clone())
            .or_else(|| agents_hold.as_ref().map(|_| agents::HOLDER.to_string()));
        self.view.held_by_agents = holder.is_none() && agents_hold.is_some();
        self.view.held_by = holder.map(|trigger| trigger.phrase()).or(agents_hold);
        self.view.paused_by = active
            .iter()
            .find(|trigger| self.paused.contains(&trigger.id))
            .map(|trigger| trigger.until())
            .or_else(|| enabled.then(|| agents::until(&paused)).flatten());
        self.view.running = active.iter().map(|trigger| trigger.id.clone()).collect();
        self.show_holds();
    }

    /// Replaces the agent holds with a fresh read and returns the previous ones.
    fn set_holds(&mut self, holds: Vec<Hold>) -> Vec<Hold> {
        let previous = std::mem::replace(&mut self.holds, holds);
        self.show_holds();
        previous
    }

    fn show_holds(&mut self) {
        self.view.agents = agents::views(&self.holds, &self.paused);
    }

    /// Takes a trigger list. A pause stays while its trigger is still in the list; agent pauses
    /// aren't triggers and stay until their agent stops working.
    fn set_triggers(&mut self, list: Vec<Trigger>) {
        self.paused.retain(|id| {
            id.starts_with(agents::PAUSE_PREFIX) || list.iter().any(|trigger| &trigger.id == id)
        });
        self.view.triggers = list;
    }

    /// Counts the time an assertion is held, saving at most once a minute while it is.
    /// `closing` ends the count as if it were released.
    fn track(&mut self, now: i64, closing: bool) {
        let holding = !closing && self.assertion.is_some() && self.view.settings.keep_history;
        if let Some((from, to)) = self.tracker.advance(holding, now, history::monotonic_ms()) {
            self.history.add(from, to, &chrono::Local);
            self.history_dirty = true;
        }
        let today = history::local_day(now);
        if self.history_dirty && (!holding || now - self.history_saved_at >= SAVE_HISTORY_EVERY_MS)
        {
            self.history.prune(today);
            let saved = self
                .history_path
                .as_ref()
                .is_none_or(|path| history::save(path, &self.history).is_ok());
            if saved {
                self.history_dirty = false;
                self.history_saved_at = now;
            }
        }
        self.view.history = self.history.recent(today, history::SHOWN_DAYS);
    }

    /// After `evaluate_triggers`: the notification for a trigger that held the Mac and has now
    /// ended, leaving nothing holding it. A Stop, a session or the battery guard taking over
    /// says nothing.
    fn trigger_ended(&self, before: Option<&str>, holds_before: &[Hold]) -> Option<String> {
        let before = before?;
        if self.view.session.is_on()
            || self.held_id.is_some()
            || self.view.running.iter().any(|id| id == before)
        {
            return None;
        }
        if before == agents::HOLDER {
            return self.agent_ended(holds_before);
        }
        let trigger = self
            .view
            .triggers
            .iter()
            .find(|trigger| trigger.id == before)?;
        Some(format!("{}. {}", trigger.ended(), can_sleep()))
    }

    /// The newest hold that was working and now waits or is gone. None while they all still
    /// work, so a setting or the battery guard letting go says nothing.
    fn agent_ended(&self, holds_before: &[Hold]) -> Option<String> {
        holds_before
            .iter()
            .filter(|hold| hold.is_working())
            .filter_map(
                |hold| match self.holds.iter().find(|now| now.id() == hold.id()) {
                    Some(now) if now.is_working() => None,
                    now => Some((hold, now.is_none())),
                },
            )
            .max_by_key(|(hold, _)| hold.updated)
            .map(|(hold, gone)| agents::ended(hold, gone, &can_sleep()))
    }

    /// Stop without a session: every running trigger and working agent is ignored until it
    /// ends, so nothing else takes over.
    fn pause_holders(&mut self) {
        let working: Vec<&Hold> = self.holds.iter().filter(|hold| hold.is_working()).collect();
        let held = self.held_id.take();
        self.view.paused_by = match held.as_deref() {
            Some(agents::HOLDER) => agents::until(&working),
            held => self
                .view
                .triggers
                .iter()
                .find(|trigger| Some(trigger.id.as_str()) == held)
                .map(|trigger| trigger.until()),
        };
        self.paused = self.view.running.clone();
        self.paused
            .extend(working.iter().map(|hold| agents::pause_key(hold)));
        self.view.held_by_agents = false;
        self.show_holds();
    }

    fn changed(&mut self) {
        self.view.revision = self.view.revision.saturating_add(1);
    }

    fn persist(&mut self) -> Result<(), String> {
        self.view.settings.validate()?;
        if let Some(recovery) = &self.view.recovery {
            return Err(format!("{recovery} Reset settings to save changes."));
        }
        if let Some(path) = &self.store_path {
            let mut stored = StoredState::new(self.view.settings.clone());
            stored.triggers = self.view.triggers.clone();
            stored.last_update_check_at = self.last_update_check_at.clone();
            store::save(path, &stored)?;
        }
        Ok(())
    }
}

impl Runtime {
    pub fn new(store_path: PathBuf) -> Self {
        let (stored, recovery) = match store::load(&store_path) {
            Ok(stored) => (stored, None),
            Err(error) => (
                StoredState::new(Settings::default()),
                Some(format!("{error} Settings file: {}.", store_path.display())),
            ),
        };
        // Back up the partly readable file once, then write what was recovered, so the next
        // launch neither backs it up again nor repeats the notes.
        if !stored.recovered.is_empty() && store::backup(&store_path).is_ok() {
            let _ = store::save(&store_path, &stored);
        }
        let history_path = store_path.with_file_name(history::FILE);
        let history = history::load(&history_path);
        let today = history::local_day(now_ms());
        Self {
            inner: Mutex::new(Inner {
                view: AppState {
                    power: power::read(),
                    lid_sleeps: lid::closing_sleeps(),
                    settings: stored.settings,
                    triggers: stored.triggers,
                    recovery,
                    recovered: stored.recovered,
                    history: history.recent(today, history::SHOWN_DAYS),
                    ..AppState::default()
                },
                agents_dir: store_path.parent().map(agents::directory),
                store_path: Some(store_path),
                history,
                history_path: Some(history_path),
                last_update_check_at: stored.last_update_check_at,
                ..Inner::default()
            }),
            wake: Notify::new(),
            update_wake: Notify::new(),
            keep_on_exit: Default::default(),
            activity: Default::default(),
        }
    }

    pub fn state(&self) -> AppState {
        self.inner
            .lock()
            .map(|inner| inner.view.clone())
            .unwrap_or_default()
    }

    /// Applies a change, then swaps the assertion, then saves. A failed save rolls the change
    /// back. A failed swap keeps the old assertion; an intent is rolled back, while the ticker
    /// (`observed`) keeps what already happened, such as a session running out, shows the error
    /// and tries again on its next tick. Returns the view and whether it changed.
    fn commit<T>(
        &self,
        change: impl FnOnce(&mut Inner, i64) -> Result<T, String>,
        observed: bool,
    ) -> Result<(AppState, bool), String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Wick's state is unavailable.")?;
        let now = now_ms();
        let previous = inner.view.clone();
        let previous_paused = inner.paused.clone();
        if let Err(error) = change(&mut inner, now) {
            inner.view = previous;
            inner.paused = previous_paused;
            return Err(error);
        }
        let mut failed = None;
        if let Err(error) = inner.reconcile(now) {
            if !observed {
                inner.view = previous;
                inner.paused = previous_paused;
                return Err(error);
            }
            failed = Some(error);
        }
        if inner.view.settings != previous.settings || inner.view.triggers != previous.triggers {
            if let Err(error) = inner.persist() {
                inner.view = previous;
                inner.paused = previous_paused;
                let _ = inner.reconcile(now);
                return Err(error);
            }
            // The notes describe what an earlier file lost; a saved change supersedes them.
            inner.view.recovered.clear();
        }
        inner.view.error = failed;
        inner.track(now, false);
        let changed = inner.view != previous;
        if changed {
            inner.changed();
        }
        Ok((inner.view.clone(), changed))
    }

    /// For intents: publishes and wakes the ticker so triggers and timers react at once.
    fn update<T>(
        &self,
        app: &AppHandle,
        change: impl FnOnce(&mut Inner, i64) -> Result<T, String>,
    ) -> Result<AppState, String> {
        let (view, _) = self.commit(change, false)?;
        publish(app, &view);
        self.wake.notify_one();
        Ok(view)
    }

    /// For the ticker: publishes only when something changed, and doesn't wake itself.
    fn update_quiet<T>(
        &self,
        app: &AppHandle,
        change: impl FnOnce(&mut Inner, i64) -> Result<T, String>,
    ) -> Result<AppState, String> {
        let (view, changed) = self.commit(change, true)?;
        if changed {
            publish(app, &view);
        }
        Ok(view)
    }

    /// Picks up a session the previous run saved for an update restart in this boot.
    pub fn resume(&self, app: &AppHandle) {
        let Ok(directory) = app.path().app_data_dir() else {
            return;
        };
        if let Some(session) = crate::status::resumable(&directory, now_ms()) {
            let _ = self.update(app, |inner, _| {
                inner.view.session = session;
                Ok(())
            });
        }
    }

    /// Lets the next launch resume the session, for a restart Wick starts itself.
    pub fn keep_session_on_exit(&self, app: &AppHandle) {
        self.keep_on_exit
            .store(true, std::sync::atomic::Ordering::SeqCst);
        if let (Ok(directory), Ok(mut inner)) = (app.path().app_data_dir(), self.inner.lock()) {
            inner.changed();
            crate::status::write(&directory, &inner.view, true);
        }
    }

    pub fn keeps_session_on_exit(&self) -> bool {
        self.keep_on_exit.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Saves the time counted so far, for a quit or restart that keeps the session.
    pub fn flush_history(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.track(now_ms(), true);
        }
    }

    pub fn clear_history(&self, app: &AppHandle) -> Result<AppState, String> {
        self.update(app, |inner, now| {
            if let Some(path) = &inner.history_path {
                history::remove(path)?;
            }
            let holding = inner.assertion.is_some();
            inner.tracker.advance(holding, now, history::monotonic_ms());
            inner.history = History::default();
            inner.history_dirty = false;
            Ok(())
        })
    }

    pub fn extend(&self, app: &AppHandle, minutes: u32) -> Result<AppState, String> {
        self.update(app, |inner, now| {
            inner.view.session = inner.view.session.extend(minutes, now)?;
            Ok(())
        })
    }

    pub fn start(&self, app: &AppHandle, request: Request) -> Result<AppState, String> {
        let power = power::read();
        self.update(app, |inner, _| {
            inner.view.power = power;
            if let Some(reason) = power::stop_reason(&power, &inner.view.settings.guard()) {
                let reason = reason.trim_start_matches("Stopped: ");
                return Err(format!(
                    "Not started: {reason}. Plug in, or change it in Settings → Battery."
                ));
            }
            inner.view.session = Session::start(request, &chrono::Local::now())?;
            inner.view.notice = None;
            Ok(())
        })
    }

    /// Ends the session. With no session, it pauses the trigger holding the Mac awake.
    pub fn stop(&self, app: &AppHandle) -> Result<AppState, String> {
        self.update(app, |inner, _| {
            if !inner.view.session.is_on() && inner.view.held_by.take().is_some() {
                inner.pause_holders();
            }
            inner.view.session = Session::Off;
            inner.view.notice = None;
            Ok(())
        })
    }

    pub fn resume_triggers(&self, app: &AppHandle) -> Result<AppState, String> {
        self.update(app, |inner, _| {
            inner.paused.clear();
            inner.view.paused_by = None;
            inner.view.held_by = None;
            inner.view.held_by_agents = false;
            inner.show_holds();
            Ok(())
        })
    }

    pub fn save_triggers(&self, app: &AppHandle, list: Vec<Trigger>) -> Result<AppState, String> {
        triggers::validate_all(&list)?;
        self.update(app, |inner, _| {
            inner.set_triggers(list);
            Ok(())
        })
    }

    pub fn start_default(&self, app: &AppHandle) -> Result<AppState, String> {
        let request = match self.state().settings.start_minutes {
            Some(minutes) => Request::For { minutes },
            None => Request::Indefinite,
        };
        self.start(app, request)
    }

    /// Stops whatever keeps the Mac awake (pausing a trigger), or starts a session.
    pub fn toggle(&self, app: &AppHandle) -> Result<AppState, String> {
        let state = self.state();
        if state.session.is_on() || state.held_by.is_some() {
            self.stop(app)
        } else {
            self.start_default(app)
        }
    }

    pub fn save_settings(&self, app: &AppHandle, settings: Settings) -> Result<AppState, String> {
        settings.validate()?;
        self.update(app, |inner, _| {
            inner.view.settings = settings;
            Ok(())
        })
    }

    /// The OS owns launch at login; the setting mirrors it on every launch.
    pub fn sync_launch_at_login(&self, app: &AppHandle) {
        use tauri_plugin_autostart::ManagerExt;
        if let Ok(enabled) = app.autolaunch().is_enabled() {
            if let Ok(mut inner) = self.inner.lock() {
                inner.view.settings.launch_at_login = enabled;
            }
        }
    }

    pub fn set_display(&self, app: &AppHandle, on: bool) -> Result<AppState, String> {
        let settings = Settings {
            keep_display_on: on,
            ..self.state().settings
        };
        self.save_settings(app, settings)
    }

    pub fn reset_store(&self, app: &AppHandle) -> Result<AppState, String> {
        self.update(app, |inner, _| {
            let settings = Settings {
                launch_at_login: inner.view.settings.launch_at_login,
                ..Settings::default()
            };
            if let Some(path) = &inner.store_path {
                let mut stored = StoredState::new(settings.clone());
                stored.triggers = inner.view.triggers.clone();
                stored.last_update_check_at = inner.last_update_check_at.clone();
                store::reset(path, &stored)?;
            }
            inner.view.settings = settings;
            inner.view.recovery = None;
            inner.view.recovered.clear();
            Ok(())
        })
    }

    /// Reads what the current state needs, then applies it in one update: triggers, screen lock,
    /// what the popover shows, and ending a session that ran out or tripped the battery guard.
    /// Returns when to look again.
    pub fn tick(&self, app: &AppHandle) -> Duration {
        let now = now_ms();
        let snapshot = self.state();
        let visible = app
            .get_webview_window("main")
            .and_then(|window| window.is_visible().ok())
            .unwrap_or(false);
        let power = power::read();
        let enabled = |kind| {
            snapshot
                .triggers
                .iter()
                .any(|trigger| trigger.enabled && trigger.kind == kind)
        };
        let processes = if triggers::needs_processes(&snapshot.triggers) {
            processes::scan(enabled(TriggerKind::App))
        } else {
            Vec::new()
        };
        let counters = activity::read(&snapshot.triggers, history::monotonic_ms() as i64);
        let busy = self
            .activity
            .lock()
            .map(|mut monitor| monitor.update(&snapshot.triggers, counters))
            .unwrap_or_default();
        let context = triggers::Context {
            busy: &busy,
            processes: &processes,
            on_power: !power.on_battery,
            external_display: enabled(TriggerKind::Display) && display::external_connected(),
            clock: local_clock(),
        };
        let holding =
            snapshot.session.is_on() || snapshot.held_by.is_some() || snapshot.paused_by_lock;
        let locked = snapshot.settings.pause_when_locked && holding && lock::screen_locked();
        let others = visible
            .then(others::read)
            .flatten()
            .map(|list| list.into_iter().map(Other::clipped).collect::<Vec<_>>());
        let lid_sleeps = visible.then(lid::closing_sleeps);
        let agents_dir = self
            .inner
            .lock()
            .ok()
            .and_then(|inner| inner.agents_dir.clone());
        let holds = agents_dir
            .as_deref()
            .map(|directory| agents::read_all(directory, now / 1000, agents::alive))
            .unwrap_or_default()
            .into_iter()
            .map(|hold| agents::settle(hold, crate::core::processes::stopped))
            .collect();
        let mut ended: Option<(String, bool)> = None;
        let result = self.update_quiet(app, |inner, now| {
            inner.view.power = power;
            inner.view.paused_by_lock = locked;
            if let Some(others) = others {
                inner.view.others = others;
            }
            if let Some(lid_sleeps) = lid_sleeps {
                inner.view.lid_sleeps = lid_sleeps;
            }
            let before = inner.held_id.clone();
            let holds_before = inner.set_holds(holds);
            inner.evaluate_triggers(&context, &power);
            if let Some(message) = inner.trigger_ended(before.as_deref(), &holds_before) {
                ended = Some((message, inner.view.settings.notify_on_trigger));
            }
            if let Due::End { notice, message } = due(&inner.view, power, now) {
                inner.view.session = Session::Off;
                inner.view.notice = notice;
                let message = match &inner.view.held_by {
                    Some(phrase) if message.starts_with("Session ended") => {
                        format!("Session ended. Still awake while {phrase}.")
                    }
                    _ => message,
                };
                ended = Some((message, inner.view.settings.notify_on_end));
            }
            Ok(())
        });
        if let Some((message, true)) = ended.filter(|_| result.is_ok()) {
            notify(app, &message);
        }
        let state = result.unwrap_or(snapshot);
        #[cfg(target_os = "linux")]
        tray::panel::refresh();
        tray::update(app, &state, now);
        // The agents folder appears with the first hook; until then the idle tick is enough.
        let watching = state.triggers.iter().any(|trigger| trigger.enabled)
            || (state.settings.pause_when_locked && holding)
            || !state.agents.is_empty()
            || (state.settings.agents.enabled
                && agents_dir.as_deref().is_some_and(std::path::Path::is_dir))
            || visible;
        match state.session.remaining_ms(now) {
            // A floor, so a session that can't end yet never spins the ticker.
            Some(ms) => TICK.min(Duration::from_millis(ms.max(250) as u64)),
            None if state.session.is_on() || watching => TICK,
            None => IDLE_TICK,
        }
    }

    pub fn last_update_check_at(&self) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|inner| inner.last_update_check_at.clone())
    }

    /// Remembers the check across launches. A damaged settings file stays untouched.
    pub fn record_update_check(&self, at: String) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.last_update_check_at = Some(at);
            if inner.view.recovery.is_none() {
                let _ = inner.persist();
            }
        }
    }

    /// Reads holds from `directory` instead of next to the settings file.
    pub fn read_holds_from(&self, directory: PathBuf) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.agents_dir = Some(directory);
        }
    }

    /// After a connect: makes the agents folder, so the ticker reads holds every 5 s from the
    /// first hook on instead of after the next idle minute.
    pub fn expect_agents(&self) {
        let directory = self
            .inner
            .lock()
            .ok()
            .and_then(|inner| inner.agents_dir.clone());
        if let Some(directory) = directory {
            let _ = std::fs::create_dir_all(directory);
        }
        self.poke();
    }

    /// Wakes the ticker, e.g. so it polls faster while the popover is open.
    pub fn poke(&self) {
        self.wake.notify_one();
    }
}

#[derive(Debug, PartialEq)]
enum Due {
    Nothing,
    Power,
    End {
        notice: Option<String>,
        message: String,
    },
}

/// "Your Mac can sleep again." with this platform's word for the computer.
fn can_sleep() -> String {
    format!("Your {} can sleep again.", crate::core::DEVICE)
}

fn due(state: &AppState, power: Power, now: i64) -> Due {
    if state.session.expired(now) {
        return Due::End {
            notice: None,
            message: format!("Session ended. {}", can_sleep()),
        };
    }
    if state.session.is_on() {
        if let Some(reason) = power::stop_reason(&power, &state.settings.guard()) {
            return Due::End {
                message: format!("{reason}. {}", can_sleep()),
                notice: Some(reason),
            };
        }
    }
    if state.power != power {
        Due::Power
    } else {
        Due::Nothing
    }
}

/// Runs an intent from the tray, a shortcut or a link off the main thread, so a slow system
/// call never freezes the menu bar, and shows its error as a notification.
pub fn act(
    app: &AppHandle,
    intent: impl FnOnce(&AppHandle, &Runtime) -> Result<AppState, String> + Send + 'static,
) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(runtime) = app.try_state::<Arc<Runtime>>() else {
            return;
        };
        if let Err(error) = intent(&app, &runtime) {
            notify(&app, &error);
        }
    });
}

fn notify(app: &AppHandle, title: &str) {
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title(title).show();
}

pub fn publish(app: &AppHandle, view: &AppState) {
    tray::update(app, view, now_ms());
    if let Ok(directory) = app.path().app_data_dir() {
        let resume = app
            .try_state::<Arc<Runtime>>()
            .is_some_and(|runtime| runtime.keeps_session_on_exit());
        crate::status::write(&directory, view, resume);
    }
    crate::popover::set_theme(
        app,
        match view.settings.theme {
            Theme::System => None,
            Theme::Light => Some(tauri::Theme::Light),
            Theme::Dark => Some(tauri::Theme::Dark),
        },
    );
    let _ = app.emit("state_changed", view);
}

pub fn start_ticker(app: AppHandle, runtime: Arc<Runtime>) {
    tauri::async_runtime::spawn(async move {
        loop {
            let wait = runtime.tick(&app);
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = runtime.wake.notified() => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_say_how_long() {
        assert_eq!(
            assertion_name(&Session::Indefinite { started_at: 0 }, None),
            "Wick: awake until stopped"
        );
        assert_eq!(
            assertion_name(&Session::Off, Some("Xcode is running")),
            "Wick: awake while Xcode is running"
        );
        assert!(assertion_name(
            &Session::For {
                started_at: 0,
                ends_at: 3_600_000
            },
            Some("Xcode")
        )
        .starts_with("Wick: awake until "));
    }

    #[test]
    fn due_ends_on_time_or_low_battery() {
        let battery = Power {
            on_battery: true,
            percent: Some(10),
            low_power_mode: false,
        };
        let timed = AppState {
            session: Session::For {
                started_at: 0,
                ends_at: 1000,
            },
            ..AppState::default()
        };
        assert_eq!(due(&timed, Power::default(), 999), Due::Nothing);
        assert_eq!(
            due(&timed, Power::default(), 1000),
            Due::End {
                notice: None,
                message: format!("Session ended. {}", can_sleep())
            }
        );
        assert_eq!(
            due(&timed, battery, 10),
            Due::End {
                notice: Some("Stopped: battery below 20%".into()),
                message: format!("Stopped: battery below 20%. {}", can_sleep())
            }
        );
    }

    fn trigger(id: &str, kind: TriggerKind) -> Trigger {
        Trigger {
            id: id.into(),
            kind,
            name: "x".into(),
            path: None,
            schedule: None,
            threshold: None,
            enabled: true,
        }
    }

    #[test]
    fn a_failed_save_rolls_back_and_an_unchanged_commit_stays_quiet() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        std::fs::write(&path, "{ damaged").unwrap();
        let runtime = Runtime::new(path);
        let before = runtime.state();
        let result = runtime.commit(
            |inner, _| {
                inner.view.settings.start_minutes = Some(30);
                Ok(())
            },
            false,
        );
        assert!(result.is_err());
        assert_eq!(runtime.state(), before);
        let (view, changed) = runtime.commit(|_, _| Ok(()), false).unwrap();
        assert!(!changed);
        assert_eq!(view.revision, before.revision);
    }

    #[test]
    fn a_failed_trigger_removal_keeps_the_trigger_paused() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        std::fs::create_dir(&path).unwrap();
        let runtime = Runtime::default();
        let plugged = triggers::Context {
            on_power: true,
            ..triggers::Context::default()
        };
        {
            let mut inner = runtime.inner.lock().unwrap();
            inner.view.triggers = vec![trigger("p", TriggerKind::Power)];
            inner.paused = vec!["p".into()];
            inner.evaluate_triggers(&plugged, &Power::default());
            inner.store_path = Some(path);
        }
        let result = runtime.commit(
            |inner, _| {
                inner.set_triggers(Vec::new());
                Ok(())
            },
            false,
        );
        assert!(result.is_err());
        let mut inner = runtime.inner.lock().unwrap();
        inner.evaluate_triggers(&plugged, &Power::default());
        assert_eq!(inner.view.held_by, None);
        assert_eq!(inner.view.paused_by.as_deref(), Some("you unplug"));
    }

    #[test]
    fn the_assertion_is_remade_when_the_clock_moves() {
        let until = 10_000 + 3_600_000 + TIMEOUT_MARGIN.as_millis() as u64;
        assert!(!timeout_drifted(Some(3_600_000), Some(until), 10_000));
        assert!(!timeout_drifted(Some(3_590_000), Some(until), 20_000));
        assert!(timeout_drifted(Some(7_190_000), Some(until), 20_000));
        assert!(timeout_drifted(Some(0), Some(until), 20_000));
        assert!(!timeout_drifted(None, Some(until), 20_000));
        assert!(!timeout_drifted(Some(60_000), None, 20_000));
    }

    #[test]
    fn a_session_runs_out_even_when_the_handover_assertion_is_refused() {
        let runtime = Runtime::default();
        let start = now_ms();
        {
            let mut inner = runtime.inner.lock().unwrap();
            inner.refuse_assertions = true;
            inner.view.session = Session::For {
                started_at: start - 60_000,
                ends_at: start - 1,
            };
            inner.view.held_by = Some("on power".into());
        }
        let ended = |inner: &mut Inner, _| {
            inner.view.session = Session::Off;
            Ok(())
        };
        assert!(runtime.commit(ended, false).is_err());
        assert!(runtime.state().session.is_on());

        let (view, changed) = runtime.commit(ended, true).unwrap();
        assert!(changed);
        assert_eq!(view.session, Session::Off);
        assert_eq!(view.error.as_deref(), Some("The assertion was refused."));

        runtime.inner.lock().unwrap().refuse_assertions = false;
        let (view, _) = runtime.commit(|_, _| Ok(()), true).unwrap();
        assert_eq!(view.error, None);
    }

    #[test]
    fn a_partly_damaged_file_is_backed_up_once_and_its_notes_last_until_a_save() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"version":1,"settings":{"theme":"dark","iconClick":42}}"#,
        )
        .unwrap();
        let backups = || {
            std::fs::read_dir(directory.path())
                .unwrap()
                .filter(|entry| {
                    let name = entry.as_ref().unwrap().file_name();
                    name.to_string_lossy().contains(".bak-")
                })
                .count()
        };
        let runtime = Runtime::new(path.clone());
        assert_eq!(runtime.state().recovered.len(), 1);
        assert_eq!(backups(), 1);
        runtime.record_update_check("2026-11-10T00:00:00Z".into());
        assert_eq!(runtime.state().recovered.len(), 1);

        let again = Runtime::new(path.clone());
        assert!(again.state().recovered.is_empty());
        assert_eq!(again.state().settings.theme, Theme::Dark);
        assert_eq!(backups(), 1);
        let (view, _) = runtime
            .commit(
                |inner, _| {
                    inner.view.settings.start_minutes = Some(30);
                    Ok(())
                },
                false,
            )
            .unwrap();
        assert!(view.recovered.is_empty());
    }

    #[test]
    fn evaluation_keeps_a_pause_until_its_trigger_ends() {
        let mut inner = Inner::default();
        inner.view.triggers = vec![trigger("p", TriggerKind::Power)];
        let plugged = triggers::Context {
            on_power: true,
            ..triggers::Context::default()
        };
        inner.evaluate_triggers(&plugged, &Power::default());
        assert_eq!(inner.view.held_by.as_deref(), Some("on power"));
        inner.paused = vec!["p".into()];
        inner.evaluate_triggers(&plugged, &Power::default());
        assert_eq!(inner.view.held_by, None);
        assert_eq!(inner.view.paused_by.as_deref(), Some("you unplug"));
        inner.evaluate_triggers(&triggers::Context::default(), &Power::default());
        assert!(inner.paused.is_empty());
        assert_eq!(inner.view.paused_by, None);
        inner.evaluate_triggers(&plugged, &Power::default());
        assert_eq!(inner.view.held_by.as_deref(), Some("on power"));
    }

    #[test]
    fn a_trigger_that_ends_says_so_unless_something_else_holds() {
        let mut inner = Inner::default();
        let mut xcode = trigger("x", TriggerKind::App);
        xcode.name = "Xcode".into();
        inner.view.triggers = vec![xcode, trigger("p", TriggerKind::Power)];
        let plugged = triggers::Context {
            on_power: true,
            ..triggers::Context::default()
        };
        inner.evaluate_triggers(&plugged, &Power::default());
        let before = inner.held_id.clone();
        inner.evaluate_triggers(&triggers::Context::default(), &Power::default());
        assert_eq!(
            inner.trigger_ended(before.as_deref(), &[]).as_deref(),
            Some(format!("Unplugged. {}", can_sleep()).as_str())
        );
        inner.evaluate_triggers(&plugged, &Power::default());
        inner.view.session = Session::Indefinite { started_at: 0 };
        inner.evaluate_triggers(&triggers::Context::default(), &Power::default());
        assert_eq!(inner.trigger_ended(Some("p"), &[]), None);
        inner.view.session = Session::Off;
        let low = Power {
            on_battery: true,
            percent: Some(5),
            low_power_mode: false,
        };
        inner.evaluate_triggers(&plugged, &low);
        assert_eq!(inner.trigger_ended(Some("p"), &[]), None);
        assert_eq!(inner.trigger_ended(None, &[]), None);
    }

    fn agent(session: &str, state: agents::State) -> Hold {
        agents::next(
            None,
            agents::Update {
                agent: agents::Agent::Claude,
                session: session.into(),
                label: "wick".into(),
                cwd: None,
                state,
                pid: None,
                pid_start: None,
            },
            100,
        )
    }

    /// Compares `value` with a fixture the frontend's unit tests parse through its Zod schemas,
    /// so both sides agree on every field. `WICK_UPDATE_FIXTURES=1` rewrites it.
    fn shared_fixture(name: &str, value: &impl Serialize) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/fixtures")
            .join(name);
        let text = serde_json::to_string_pretty(value).unwrap() + "\n";
        if std::env::var_os("WICK_UPDATE_FIXTURES").is_some() {
            std::fs::write(&path, &text).unwrap();
        }
        let saved = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            saved.replace("\r\n", "\n"),
            text,
            "{name} is out of date; run with WICK_UPDATE_FIXTURES=1"
        );
    }

    #[test]
    fn snapshots_match_the_frontend_fixtures() {
        use crate::core::connect::{Agent, Connection, Status};
        use agents::State::{Waiting, Working};
        let mut inner = Inner::default();
        let mut codex = agent("b", Working);
        codex.agent = agents::Agent::Codex;
        codex.label = "margin".into();
        inner.set_holds(vec![agent("a", Waiting), codex]);
        inner.evaluate_triggers(&triggers::Context::default(), &Power::default());
        assert_eq!(inner.view.held_by.as_deref(), Some("Codex works"));
        shared_fixture("state.json", &inner.view);
        let connection = |agent: Agent, status, file: &str, error: Option<&str>| Connection {
            agent,
            name: agent.name(),
            status,
            file: file.into(),
            error: error.map(String::from),
        };
        shared_fixture(
            "connections.json",
            &[
                connection(
                    Agent::Claude,
                    Status::Error,
                    "~/.claude/settings.json",
                    Some("~/.claude/settings.json isn’t valid JSON. Wick left it unchanged."),
                ),
                connection(Agent::Codex, Status::Connected, "~/.codex/hooks.json", None),
            ],
        );
    }

    #[test]
    fn working_agents_hold_like_a_trigger() {
        use agents::State::{Waiting, Working};
        let mut inner = Inner::default();
        let idle = triggers::Context::default();
        inner.set_holds(vec![agent("a", Working), agent("b", Waiting)]);
        inner.evaluate_triggers(&idle, &Power::default());
        assert_eq!(inner.view.held_by.as_deref(), Some("Claude Code works"));
        assert_eq!(inner.held_id.as_deref(), Some(agents::HOLDER));
        assert_eq!(inner.view.agents.len(), 2);
        inner.set_holds(vec![agent("a", Working), agent("b", Working)]);
        inner.evaluate_triggers(&idle, &Power::default());
        assert_eq!(inner.view.held_by.as_deref(), Some("2 agents work"));
        inner.view.triggers = vec![trigger("p", TriggerKind::Power)];
        let plugged = triggers::Context {
            on_power: true,
            ..triggers::Context::default()
        };
        inner.evaluate_triggers(&plugged, &Power::default());
        assert_eq!(inner.view.held_by.as_deref(), Some("on power"));
        inner.view.triggers.clear();
        inner.view.settings.agents.enabled = false;
        inner.evaluate_triggers(&idle, &Power::default());
        assert_eq!(inner.view.held_by, None);
        assert_eq!(inner.view.agents.len(), 2);
        inner.view.settings.agents.enabled = true;
        let low = Power {
            on_battery: true,
            percent: Some(5),
            low_power_mode: false,
        };
        inner.evaluate_triggers(&idle, &low);
        assert_eq!(inner.view.held_by, None);
    }

    #[test]
    fn stop_pauses_working_agents_until_they_stop() {
        use agents::State::{Waiting, Working};
        let mut inner = Inner::default();
        let idle = triggers::Context::default();
        inner.set_holds(vec![agent("a", Working)]);
        inner.evaluate_triggers(&idle, &Power::default());
        inner.view.held_by = None;
        inner.pause_holders();
        assert_eq!(
            inner.view.paused_by.as_deref(),
            Some("Claude Code finishes")
        );
        inner.evaluate_triggers(&idle, &Power::default());
        assert_eq!(inner.view.held_by, None);
        assert_eq!(
            inner.view.paused_by.as_deref(),
            Some("Claude Code finishes")
        );
        inner.set_holds(vec![agent("a", Waiting)]);
        inner.evaluate_triggers(&idle, &Power::default());
        assert!(inner.paused.is_empty());
        assert_eq!(inner.view.paused_by, None);
        inner.set_holds(vec![agent("a", Working)]);
        inner.evaluate_triggers(&idle, &Power::default());
        assert!(inner.view.held_by.is_some());
    }

    #[test]
    fn editing_triggers_keeps_a_stop_on_agents() {
        use agents::State::Working;
        let mut inner = Inner::default();
        let idle = triggers::Context::default();
        inner.view.triggers = vec![trigger("p", TriggerKind::Power)];
        inner.set_holds(vec![agent("a", Working)]);
        inner.evaluate_triggers(&idle, &Power::default());
        assert!(inner.view.held_by_agents);
        assert!(!inner.view.agents[0].paused);
        inner.view.held_by = None;
        inner.pause_holders();
        assert!(inner.view.agents[0].paused);
        inner.set_triggers(vec![trigger("q", TriggerKind::Power)]);
        inner.evaluate_triggers(&idle, &Power::default());
        assert_eq!(inner.view.held_by, None);
        assert!(!inner.view.held_by_agents);
        assert_eq!(
            inner.view.paused_by.as_deref(),
            Some("Claude Code finishes")
        );
        assert!(inner.view.agents[0].paused);
    }

    #[test]
    fn a_trigger_holding_is_not_an_agent_hold() {
        use agents::State::Working;
        let mut inner = Inner::default();
        inner.view.triggers = vec![trigger("p", TriggerKind::Power)];
        inner.set_holds(vec![agent("a", Working)]);
        let plugged = triggers::Context {
            on_power: true,
            ..triggers::Context::default()
        };
        inner.evaluate_triggers(&plugged, &Power::default());
        assert_eq!(inner.view.held_by.as_deref(), Some("on power"));
        assert!(!inner.view.held_by_agents);
    }

    #[test]
    fn the_last_working_agent_says_when_it_waits_or_finishes() {
        use agents::State::{Waiting, Working};
        let mut inner = Inner::default();
        let idle = triggers::Context::default();
        let step = |inner: &mut Inner, holds: Vec<Hold>| {
            let before = inner.held_id.clone();
            let previous = inner.set_holds(holds);
            inner.evaluate_triggers(&idle, &Power::default());
            inner.trigger_ended(before.as_deref(), &previous)
        };
        assert_eq!(step(&mut inner, vec![agent("a", Working)]), None);
        assert_eq!(
            step(&mut inner, vec![agent("a", Waiting)]).as_deref(),
            Some("Claude Code is waiting for you in wick.")
        );
        step(&mut inner, vec![agent("a", Working), agent("b", Working)]);
        assert_eq!(step(&mut inner, vec![agent("b", Working)]), None);
        assert_eq!(
            step(&mut inner, Vec::new()),
            Some(format!("Claude Code finished in wick. {}", can_sleep()))
        );
        step(&mut inner, vec![agent("a", Working)]);
        inner.view.settings.agents.enabled = false;
        assert_eq!(step(&mut inner, vec![agent("a", Working)]), None);
        inner.view.settings.agents.enabled = true;
        step(&mut inner, vec![agent("a", Working)]);
        inner.view.session = Session::Indefinite { started_at: 0 };
        assert_eq!(step(&mut inner, Vec::new()), None);
    }

    #[test]
    fn damaged_settings_are_never_overwritten() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        std::fs::write(&path, "{ damaged").unwrap();
        let runtime = Runtime::new(path.clone());
        let mut inner = runtime.inner.lock().unwrap();
        assert!(inner.view.recovery.is_some());
        inner.view.settings.keep_display_on = true;
        assert!(inner.persist().unwrap_err().contains("Reset settings"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ damaged");
    }

    #[test]
    fn history_saves_when_counting_stops_and_loads_on_the_next_launch() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        let noon = chrono::Local::now()
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .and_then(|time| time.and_local_timezone(chrono::Local).earliest())
            .unwrap()
            .timestamp_millis();
        {
            let runtime = Runtime::new(path.clone());
            let mut inner = runtime.inner.lock().unwrap();
            inner.history.add(noon - 120_000, noon, &chrono::Local);
            inner.history_dirty = true;
            inner.track(noon, true);
            assert!(!inner.history_dirty);
            assert_eq!(inner.view.history.len(), 7);
            assert_eq!(inner.view.history[6].minutes, 2);
        }
        let today = Runtime::new(path).state().history;
        assert_eq!(today.last().unwrap().minutes, 2);
    }

    #[test]
    fn saved_settings_load_on_the_next_launch() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        {
            let runtime = Runtime::new(path.clone());
            let mut inner = runtime.inner.lock().unwrap();
            inner.view.settings.start_minutes = Some(45);
            inner.persist().unwrap();
        }
        assert_eq!(Runtime::new(path).state().settings.start_minutes, Some(45));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn reconcile_holds_one_assertion_matching_the_session() {
        let ours = || {
            let pid = std::process::id() as i32;
            assertion::list()
                .unwrap()
                .into_iter()
                .filter(|held| held.pid == pid && held.name.starts_with("Wick: "))
                .map(|held| held.assert_type)
                .collect::<Vec<_>>()
        };
        let mut inner = Inner::default();
        let now = now_ms();
        inner.view.session = Session::Indefinite { started_at: now };
        inner.reconcile(now).unwrap();
        assert_eq!(ours(), ["PreventUserIdleSystemSleep"]);
        inner.view.settings.keep_display_on = true;
        inner.reconcile(now).unwrap();
        assert_eq!(ours(), ["PreventUserIdleDisplaySleep"]);
        inner.view.session = Session::Off;
        inner.reconcile(now).unwrap();
        assert!(ours().is_empty());
        inner.view.session = Session::Indefinite { started_at: now };
        inner.view.paused_by_lock = true;
        inner.reconcile(now).unwrap();
        assert!(ours().is_empty());
        inner.view.paused_by_lock = false;
        inner.reconcile(now).unwrap();
        assert_eq!(ours(), ["PreventUserIdleDisplaySleep"]);
    }
}
