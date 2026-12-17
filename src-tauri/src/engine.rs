//! 节奏引擎：纯函数快照计算（可单测）+ 常驻 tick 循环。
//! 引擎跑在 Rust 进程，窗口只是订阅者。

use crate::holidays::HolidayStore;
use crate::model::{
    weekday_index, LegalDaysSettings, PomodoroSettings, PulseState, Schedule, StateKind, TimerMode,
};
use crate::state::AppState;
use crate::{tray, windows};
use chrono::{Duration, Local, NaiveDate, NaiveTime, Timelike};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// 番茄钟当前所处阶段
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum PomodoroPhase {
    #[default]
    Focus,
    ShortBreak,
    LongBreak,
}

/// 番茄钟快照附加信息（仅 pomodoro 模式下填充）
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PomodoroSnapshot {
    pub phase: PomodoroPhase,
    pub round: u32,
    pub total_rounds: u32,
    pub paused: bool,
    pub waiting_next: bool,
    pub completed_today: u32,
    pub note: Option<String>,
}

/// 引擎每秒推送的快照，也是 tick / transition 事件的载荷
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PulseSnapshot {
    pub state: Option<PulseState>,
    pub block_note: Option<String>,
    pub block_id: Option<String>,
    pub remaining_secs: i64,
    /// 当前块已进行比例 0~1
    pub progress: f64,
    /// 下一个切换点 "HH:MM"
    pub next_at: Option<String>,
    pub next_state_label: Option<String>,
    pub schedule_name: Option<String>,
    /// "HH:MM:SS" 引擎时钟
    pub now: String,
    pub is_idle: bool,
    /// 总开关是否开启；停止时其余字段清零
    pub running: bool,
    /// 当前生效的计时模式
    pub mode: TimerMode,
    /// 番茄钟专属快照信息（schedule 模式下为 None）
    pub pomodoro: Option<PomodoroSnapshot>,
}

#[derive(Clone, Debug)]
pub struct Skipped {
    pub block_id: String,
    pub date: NaiveDate,
}

/// 番茄钟运行态（纯内存状态机，支持暂停、跳过、重置与跨天完成数归零）
#[derive(Clone, Debug)]
pub struct PomodoroRuntime {
    pub initialized: bool,
    pub phase: PomodoroPhase,
    pub round: u32,
    pub remaining_secs: i64,
    pub total_secs: i64,
    pub paused: bool,
    pub waiting_next: bool,
    pub note: Option<String>,
    pub completed_today: u32,
    pub completed_date: NaiveDate,
    pub seq: u64,
}

impl Default for PomodoroRuntime {
    fn default() -> Self {
        Self {
            initialized: false,
            phase: PomodoroPhase::Focus,
            round: 1,
            remaining_secs: 25 * 60,
            total_secs: 25 * 60,
            paused: false,
            waiting_next: false,
            note: None,
            completed_today: 0,
            completed_date: Local::now().date_naive(),
            seq: 1,
        }
    }
}

impl PomodoroRuntime {
    pub fn phase_secs(cfg: &PomodoroSettings, phase: PomodoroPhase) -> i64 {
        let mins = match phase {
            PomodoroPhase::Focus => cfg.focus_mins.max(1),
            PomodoroPhase::ShortBreak => cfg.short_break_mins.max(1),
            PomodoroPhase::LongBreak => cfg.long_break_mins.max(1),
        };
        mins as i64 * 60
    }

    pub fn next_phase(&self, cfg: &PomodoroSettings) -> (PomodoroPhase, u32) {
        let interval = cfg.long_break_interval.max(1);
        match self.phase {
            PomodoroPhase::Focus => {
                if self.round >= interval {
                    (PomodoroPhase::LongBreak, self.round)
                } else {
                    (PomodoroPhase::ShortBreak, self.round)
                }
            }
            PomodoroPhase::ShortBreak => (PomodoroPhase::Focus, self.round + 1),
            PomodoroPhase::LongBreak => (PomodoroPhase::Focus, 1),
        }
    }

    pub fn ensure_initialized(&mut self, cfg: &PomodoroSettings, today: NaiveDate) {
        if self.completed_date != today {
            self.completed_date = today;
            self.completed_today = 0;
        }
        if !self.initialized {
            self.initialized = true;
            self.phase = PomodoroPhase::Focus;
            self.round = 1;
            self.total_secs = Self::phase_secs(cfg, PomodoroPhase::Focus);
            self.remaining_secs = self.total_secs;
            self.paused = false;
            self.waiting_next = false;
            self.seq = self.seq.max(1);
        }
    }

    /// 推进 1 秒。若因 auto_advance=false 停在等待手动下一段，返回刚完成的阶段以便发通知。
    pub fn tick_one_sec(
        &mut self,
        cfg: &PomodoroSettings,
        today: NaiveDate,
    ) -> Option<PomodoroPhase> {
        self.ensure_initialized(cfg, today);
        if self.paused || self.waiting_next {
            return None;
        }
        if self.remaining_secs > 1 {
            self.remaining_secs -= 1;
            return None;
        }
        // 本阶段结束
        let finished = self.phase;
        if finished == PomodoroPhase::Focus {
            self.completed_today += 1;
        }
        let (next_phase, next_round) = self.next_phase(cfg);
        self.phase = next_phase;
        self.round = next_round;
        self.total_secs = Self::phase_secs(cfg, next_phase);
        self.remaining_secs = self.total_secs;
        self.seq += 1;
        if cfg.auto_advance {
            self.paused = false;
            self.waiting_next = false;
            None
        } else {
            self.paused = true;
            self.waiting_next = true;
            Some(finished)
        }
    }

    /// 跳过当前阶段，直接切入下一阶段并开始计时（不增加完成番茄数）
    pub fn skip_phase(&mut self, cfg: &PomodoroSettings, today: NaiveDate) {
        self.ensure_initialized(cfg, today);
        let (next_phase, next_round) = self.next_phase(cfg);
        self.phase = next_phase;
        self.round = next_round;
        self.total_secs = Self::phase_secs(cfg, next_phase);
        self.remaining_secs = self.total_secs;
        self.paused = false;
        self.waiting_next = false;
        self.seq += 1;
    }

    /// 从等待确认态进入下一阶段开始倒计时
    pub fn start_next(&mut self, cfg: &PomodoroSettings, today: NaiveDate) {
        self.ensure_initialized(cfg, today);
        self.waiting_next = false;
        self.paused = false;
        self.seq += 1;
    }

    /// 重置当前阶段剩余时间
    pub fn reset_current(&mut self, cfg: &PomodoroSettings, today: NaiveDate) {
        self.ensure_initialized(cfg, today);
        self.total_secs = Self::phase_secs(cfg, self.phase);
        self.remaining_secs = self.total_secs;
        self.waiting_next = false;
        self.seq += 1;
    }

    /// 重置整套番茄周期回到第 1 轮专注
    pub fn reset_all(&mut self, cfg: &PomodoroSettings, today: NaiveDate) {
        self.initialized = true;
        self.completed_date = today;
        self.phase = PomodoroPhase::Focus;
        self.round = 1;
        self.total_secs = Self::phase_secs(cfg, PomodoroPhase::Focus);
        self.remaining_secs = self.total_secs;
        self.paused = false;
        self.waiting_next = false;
        self.seq += 1;
    }

    /// 配置变更时同步修正总时长（若尚未跑动或处于等待态则直接刷新剩余时间）
    pub fn sync_config(&mut self, cfg: &PomodoroSettings, running: bool, today: NaiveDate) {
        self.ensure_initialized(cfg, today);
        let interval = cfg.long_break_interval.max(1);
        if self.round > interval {
            self.round = interval;
        }
        let target = Self::phase_secs(cfg, self.phase);
        if !running || self.waiting_next || self.remaining_secs == self.total_secs {
            self.total_secs = target;
            self.remaining_secs = target;
        } else {
            self.total_secs = target;
            self.remaining_secs = self.remaining_secs.min(target);
        }
    }
}

/// 引擎运行期记忆（跨 tick 需要保留的判断依据）
#[derive(Default)]
pub struct EngineState {
    last_block_id: Option<String>,
    last_state: Option<PulseState>,
    /// 本次运行是否已观察过至少一个 tick：false 时引擎看到的块是「睁眼后的第一帧」
    /// （应用启动 / 停止后重开），它造成的块切换不是时间推进的，载荷 timeDriven=false
    seen_tick: bool,
    pub skipped: Option<Skipped>,
    /// 用户手动关掉休息屏且未跳过的块（该块内不再弹出）
    pub rest_dismissed_block: Option<String>,
    /// 已发送过结束预告的块 id（专注/摸鱼类，每块只发一次）
    pub pre_end_sent: Option<String>,
    /// 番茄钟模式运行态
    pub pomodoro: PomodoroRuntime,
}

impl EngineState {
    /// 清空切换记忆（启动/停止时调用），下一 tick 将当前块视作「新进入」，
    /// 且该次切换不带 timeDriven（用户是自己按的开始，不是时间到了）
    pub fn reset(&mut self) {
        self.last_block_id = None;
        self.last_state = None;
        self.seen_tick = false;
        self.rest_dismissed_block = None;
        self.pre_end_sent = None;
        self.skipped = None;
    }
}

// ---------- 纯函数部分 ----------

pub fn parse_hhmm(s: &str) -> Option<u32> {
    let s = s.trim();
    let (h, m) = s.split_once(':')?;
    let h: u32 = h.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    if h > 24 || m > 59 || (h == 24 && m != 0) {
        return None;
    }
    Some(h * 60 + m)
}

fn fmt_hhmm(mins: u32) -> String {
    format!("{:02}:{:02}", mins / 60, mins % 60)
}

/// 计算某日的「等效周几」，用于时间表匹配：
/// 调休补班日 → 1（工作日档）；法定节假日 → 6（休息日档）；其余按真实周几。
/// 查找顺序：用户手动补充（legalDays）→ 自动数据（HolidayStore，内置/下载）。
pub fn effective_weekday(
    date: NaiveDate,
    legal: Option<&LegalDaysSettings>,
    holidays: Option<&HolidayStore>,
) -> u8 {
    let real = weekday_index(date);
    let Some(legal) = legal else { return real };
    if !legal.enabled {
        return real;
    }
    let ds = date.format("%Y-%m-%d").to_string();
    if legal.workdays.iter().any(|d| d == &ds) {
        return 1;
    }
    if legal.holidays.iter().any(|d| d == &ds) {
        return 6;
    }
    if let Some(store) = holidays {
        if store.is_work_day(date) {
            return 1;
        }
        if store.is_off_day(date) {
            return 6;
        }
    }
    real
}

pub fn active_schedule<'a>(
    schedules: &'a [Schedule],
    date: NaiveDate,
    legal: Option<&LegalDaysSettings>,
    holidays: Option<&HolidayStore>,
) -> Option<&'a Schedule> {
    let day = effective_weekday(date, legal, holidays);
    schedules
        .iter()
        .find(|s| s.active_days.contains(&day))
}

/// 给定时刻计算完整快照。
/// 规则：包含当前时刻的块中取 start 最晚者（重叠时最具体的优先）；
/// 被跳过的块视作空闲；空闲时 remaining 指向下一个块的开始。
pub fn compute_snapshot(
    schedules: &[Schedule],
    states: &[PulseState],
    legal: Option<&LegalDaysSettings>,
    holidays: Option<&HolidayStore>,
    running: bool,
    date: NaiveDate,
    time: NaiveTime,
    skipped: Option<&Skipped>,
) -> PulseSnapshot {
    let now_secs =
        time.hour() as i64 * 3600 + time.minute() as i64 * 60 + time.second() as i64;
    let now_mins = now_secs / 60;

    let state_of = |id: &str| states.iter().find(|s| s.id == id).cloned();

    let schedule = active_schedule(schedules, date, legal, holidays);
    let blocks = schedule.map(|s| s.blocks.as_slice()).unwrap_or(&[]);

    // 当前块：start <= now < end，取 start 最晚
    let current = blocks
        .iter()
        .filter_map(|b| {
            let s = parse_hhmm(&b.start)?;
            let e = parse_hhmm(&b.end)?;
            if e <= s {
                return None;
            }
            let sm = s as i64;
            let em = e as i64;
            if now_mins >= sm && now_mins < em {
                Some((sm, em, b))
            } else {
                None
            }
        })
        .max_by_key(|(sm, _, _)| *sm);

    // 下一个块：start >= now（或当前块结束后紧接着的），取 start 最早
    let next = blocks
        .iter()
        .filter_map(|b| {
            let s = parse_hhmm(&b.start)?;
            let e = parse_hhmm(&b.end)?;
            if e <= s {
                return None;
            }
            Some((s as i64, e as i64, b))
        })
        .filter(|(sm, _, _)| match current {
            Some((_csm, cem, _)) => *sm >= cem, // 当前块结束之后的块
            None => *sm > now_mins,
        })
        .min_by_key(|(sm, _, _)| *sm);

    let skipped_now = skipped
        .map(|sk| sk.date == date)
        .unwrap_or(false);

    let mut snap = match current {
        Some((sm, em, b)) => {
            let is_skipped =
                skipped_now && skipped.map(|sk| sk.block_id == b.id).unwrap_or(false);
            let state = if is_skipped { None } else { state_of(&b.state_id) };
            let start_secs = sm * 60;
            let end_secs = em * 60;
            let remaining = (end_secs - now_secs).max(0);
            let progress = if end_secs > start_secs {
                ((now_secs - start_secs) as f64 / (end_secs - start_secs) as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let next_label = next
                .and_then(|(_, _, nb)| state_of(&nb.state_id))
                .map(|s| s.label);
            let is_idle = is_skipped || state.is_none();
            PulseSnapshot {
                state,
                block_note: b.note.clone(),
                block_id: Some(b.id.clone()),
                remaining_secs: remaining,
                progress,
                next_at: Some(fmt_hhmm(em as u32)),
                next_state_label: next_label,
                schedule_name: schedule.map(|s| s.name.clone()),
                now: format!("{}:{}:{}", time.hour(), time.minute(), time.second()),
                is_idle,
                running,
                mode: TimerMode::Schedule,
                pomodoro: None,
            }
        }
        None => {
            let (remaining, next_at, next_label) = match next {
                Some((sm, _, b)) => (
                    (sm * 60 - now_secs).max(0),
                    Some(fmt_hhmm(sm as u32)),
                    state_of(&b.state_id).map(|s| s.label),
                ),
                None => (0, None, None),
            };
            PulseSnapshot {
                state: None,
                block_note: None,
                block_id: None,
                remaining_secs: remaining,
                progress: 0.0,
                next_at,
                next_state_label: next_label,
                schedule_name: schedule.map(|s| s.name.clone()),
                now: format!("{}:{}:{}", time.hour(), time.minute(), time.second()),
                is_idle: true,
                running,
                mode: TimerMode::Schedule,
                pomodoro: None,
            }
        }
    };

    // 停止中：快照清零，窗口层据此显示「已停止」
    if !running {
        snap.state = None;
        snap.block_note = None;
        snap.block_id = None;
        snap.remaining_secs = 0;
        snap.progress = 0.0;
        snap.next_at = None;
        snap.next_state_label = None;
        snap.schedule_name = None;
        snap.is_idle = true;
    }
    snap
}

/// 按番茄阶段解析绑定的状态：显式配置的 id → 默认对应类型首个状态 → 任意首个状态
pub fn resolve_pomodoro_state(
    states: &[PulseState],
    cfg: &PomodoroSettings,
    phase: PomodoroPhase,
) -> Option<PulseState> {
    let (wanted_id, fallback_kind) = match phase {
        PomodoroPhase::Focus => (cfg.focus_state_id.as_deref(), StateKind::Focus),
        PomodoroPhase::ShortBreak => (cfg.short_break_state_id.as_deref(), StateKind::Rest),
        PomodoroPhase::LongBreak => (cfg.long_break_state_id.as_deref(), StateKind::Rest),
    };
    if let Some(id) = wanted_id {
        if let Some(found) = states.iter().find(|s| s.id == id) {
            return Some(found.clone());
        }
    }
    states
        .iter()
        .find(|s| s.kind == fallback_kind)
        .or_else(|| states.first())
        .cloned()
}

/// 计算番茄钟模式下的完整快照（结构与时间表模式完全一致，全部视图自动复用）
pub fn compute_pomodoro_snapshot(
    states: &[PulseState],
    cfg: &PomodoroSettings,
    rt: &PomodoroRuntime,
    running: bool,
    time: NaiveTime,
) -> PulseSnapshot {
    let now_str = format!("{}:{}:{}", time.hour(), time.minute(), time.second());
    let total_rounds = cfg.long_break_interval.max(1);
    let current_state = resolve_pomodoro_state(states, cfg, rt.phase);
    let (next_phase, _) = rt.next_phase(cfg);
    let next_label = resolve_pomodoro_state(states, cfg, next_phase).map(|s| s.label);

    let pomo_snap = PomodoroSnapshot {
        phase: rt.phase,
        round: rt.round.min(total_rounds),
        total_rounds,
        paused: rt.paused,
        waiting_next: rt.waiting_next,
        completed_today: rt.completed_today,
        note: rt.note.clone(),
    };

    if !running {
        return PulseSnapshot {
            state: None,
            block_note: rt.note.clone(),
            block_id: None,
            remaining_secs: rt.remaining_secs.max(0),
            progress: 0.0,
            next_at: None,
            next_state_label: next_label,
            schedule_name: Some("番茄钟".into()),
            now: now_str,
            is_idle: true,
            running: false,
            mode: TimerMode::Pomodoro,
            pomodoro: Some(pomo_snap),
        };
    }

    let progress = if rt.total_secs > 0 {
        ((rt.total_secs - rt.remaining_secs) as f64 / rt.total_secs as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let next_at = if !rt.paused && !rt.waiting_next {
        let eta = time + Duration::seconds(rt.remaining_secs.max(0));
        Some(format!("{:02}:{:02}", eta.hour(), eta.minute()))
    } else {
        None
    };

    PulseSnapshot {
        state: current_state,
        block_note: rt.note.clone(),
        block_id: if rt.waiting_next {
            None
        } else {
            Some(format!("pomo-{}", rt.seq))
        },
        remaining_secs: rt.remaining_secs.max(0),
        progress,
        next_at,
        next_state_label: next_label,
        schedule_name: Some(format!("番茄钟 · 第 {}/{} 轮", rt.round.min(total_rounds), total_rounds)),
        now: now_str,
        is_idle: rt.waiting_next,
        running: true,
        mode: TimerMode::Pomodoro,
        pomodoro: Some(pomo_snap),
    }
}

// ---------- 运行时部分 ----------

pub fn current_snapshot(app: &AppHandle) -> PulseSnapshot {
    let st = app.state::<AppState>();
    let now = Local::now();
    let config = st.config.read().unwrap();
    let mut engine = st.engine.write().unwrap();
    let store = st.holidays.read().unwrap();
    match config.settings.mode {
        TimerMode::Schedule => compute_snapshot(
            &config.schedules,
            &config.states,
            Some(&config.settings.legal_days),
            Some(&store),
            config.settings.running,
            now.date_naive(),
            now.time(),
            engine.skipped.as_ref(),
        ),
        TimerMode::Pomodoro => {
            engine
                .pomodoro
                .ensure_initialized(&config.settings.pomodoro, now.date_naive());
            compute_pomodoro_snapshot(
                &config.states,
                &config.settings.pomodoro,
                &engine.pomodoro,
                config.settings.running,
                now.time(),
            )
        }
    }
}

pub fn emit_tick(app: &AppHandle, snap: &PulseSnapshot) {
    let _ = app.emit(crate::EV_TICK, snap);
}

/// 块切换检测：block_id 与记忆不一致才算切换，返回 (from, time_driven) 给 transition
/// 载荷。每个运行中的 tick 调用一次，调用即代表引擎观察了这个 tick：
/// - from：上一个状态。None = 切换前没有状态（启动/重开的第一帧，或空闲段刚结束）；
/// - time_driven：切换是否时间推进造成。第一帧看到的块不算——应用启动、停止后重新
///   开始都会让引擎从零观察当前块，用户不是「时间到了」才进入它，前端不播特效；
///   空闲段结束进入块（from 同样为 None）是时间到了，仍为 true。
fn detect_block_switch(
    engine: &mut EngineState,
    snap: &PulseSnapshot,
) -> Option<(Option<PulseState>, bool)> {
    let time_driven = engine.seen_tick;
    engine.seen_tick = true;
    if snap.block_id == engine.last_block_id {
        return None;
    }
    let from = engine.last_state.clone();
    engine.last_block_id = snap.block_id.clone();
    engine.last_state = snap.state.clone();
    engine.rest_dismissed_block = None;
    Some((from, time_driven))
}

/// 单次 tick：计算快照 → 处理切换副作用 → 推送
fn tick_once(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let now = Local::now();
    let st = app.state::<AppState>();
    let config = st.config.read().unwrap();
    let mut engine = st.engine.write().unwrap();
    let store = st.holidays.read().unwrap();

    // 过期的跳过标记（跨天）自动清除
    if let Some(sk) = &engine.skipped {
        if sk.date != now.date_naive() {
            engine.skipped = None;
        }
    }

    let notifications = config.settings.notifications;
    let running = config.settings.running;
    let end_reminders = config.settings.end_reminders;
    let mode = config.settings.mode;

    let mut finished_waiting: Option<PomodoroPhase> = None;
    let snap = match mode {
        TimerMode::Schedule => compute_snapshot(
            &config.schedules,
            &config.states,
            Some(&config.settings.legal_days),
            Some(&store),
            running,
            now.date_naive(),
            now.time(),
            engine.skipped.as_ref(),
        ),
        TimerMode::Pomodoro => {
            engine
                .pomodoro
                .ensure_initialized(&config.settings.pomodoro, now.date_naive());
            if running {
                finished_waiting = engine
                    .pomodoro
                    .tick_one_sec(&config.settings.pomodoro, now.date_naive());
            }
            compute_pomodoro_snapshot(
                &config.states,
                &config.settings.pomodoro,
                &engine.pomodoro,
                running,
                now.time(),
            )
        }
    };
    drop(config);
    drop(store);

    // 停止中：不检测切换、不通知、不弹休息屏，只推快照
    if !running {
        let need_cleanup = engine.last_block_id.is_some();
        engine.reset();
        drop(engine);
        if need_cleanup {
            windows::hide_rest(app);
            let _ = app.emit(crate::EV_REST_DISMISSED, ());
        }
        emit_tick(app, &snap);
        tray::update(app, None);
        return Ok(());
    }

    // 番茄钟手动确认模式：阶段刚归零且停在等待下一段时，发出系统提醒并收起休息屏
    if let Some(finished) = finished_waiting {
        if notifications {
            let phase_name = match finished {
                PomodoroPhase::Focus => "专注",
                PomodoroPhase::ShortBreak => "短休息",
                PomodoroPhase::LongBreak => "长休息",
            };
            let next_name = snap
                .state
                .as_ref()
                .map(|s| s.label.as_str())
                .unwrap_or("下一阶段");
            let _ = app
                .notification()
                .builder()
                .title("番茄阶段已完成")
                .body(format!("{phase_name}已结束，点击「开始下一段」进入「{next_name}」"))
                .show();
        }
    }

    let in_rest = !snap.is_idle
        && snap
            .state
            .as_ref()
            .map(|s| s.kind == StateKind::Rest)
            .unwrap_or(false);

    // 状态反应 · 结束预告：专注类提前 5 分钟、摸鱼类提前 2 分钟各提醒一次。
    // 同一块只发一次（记 block_id），空闲/跳过/短块不触发。
    if notifications && end_reminders && !snap.is_idle {
        if let (Some(state), Some(block_id)) = (&snap.state, &snap.block_id) {
            let threshold: i64 = match state.kind {
                StateKind::Focus => 300,
                StateKind::Slack => 120,
                _ => 0,
            };
            let already = engine.pre_end_sent.as_deref() == Some(block_id.as_str());
            if threshold > 0 && !already && (1..=threshold).contains(&snap.remaining_secs) {
                engine.pre_end_sent = Some(block_id.clone());
                let mins = (snap.remaining_secs / 60).max(1);
                let body = match state.kind {
                    StateKind::Focus => {
                        format!("「{}」还剩约 {} 分钟，准备收尾 ✍️", state.label, mins)
                    }
                    StateKind::Slack => {
                        format!("摸鱼时间快结束啦，「{}」还剩约 {} 分钟 🐟", state.label, mins)
                    }
                    _ => String::new(),
                };
                if !body.is_empty() {
                    let _ = app
                        .notification()
                        .builder()
                        .title("块结束预告")
                        .body(body)
                        .show();
                }
            }
        }
    }

    // 块切换检测（timeDriven 的语义见 detect_block_switch：首帧/重开的切换不是时间到了）
    if let Some((from_state, time_driven)) = detect_block_switch(&mut engine, &snap) {
        let was_rest = from_state
            .as_ref()
            .map(|s| s.kind == StateKind::Rest)
            .unwrap_or(false);

        let payload =
            serde_json::json!({ "from": from_state, "to": &snap, "timeDriven": time_driven });
        let _ = app.emit(crate::EV_TRANSITION, &payload);

        // 系统通知（手动等待下一段时已有专门提醒，不重复发）
        if notifications && !snap.is_idle {
            if let Some(state) = &snap.state {
                let until = snap
                    .next_at
                    .as_deref()
                    .map(|t| format!("，直到 {t}"))
                    .unwrap_or_default();
                let note = snap
                    .block_note
                    .as_deref()
                    .filter(|n| !n.trim().is_empty())
                    .map(|n| format!(" · {n}"))
                    .unwrap_or_default();
                let _ = app
                    .notification()
                    .builder()
                    .title("节奏切换")
                    .body(format!("进入「{}」{}{}", state.label, until, note))
                    .show();
            }
        }

        // 全屏休息接管
        if in_rest {
            windows::show_rest(app);
        } else if was_rest {
            windows::hide_rest(app);
            let _ = app.emit(crate::EV_REST_DISMISSED, ());
            // 休息结束的回归提醒
            if notifications {
                let _ = app
                    .notification()
                    .builder()
                    .title("休息结束")
                    .body(format!(
                        "回到「{}」{}",
                        snap.state.as_ref().map(|s| s.label.as_str()).unwrap_or("自由时间"),
                        snap.next_at
                            .as_deref()
                            .map(|t| format!("，直到 {t}"))
                            .unwrap_or_default()
                    ))
                    .show();
            }
        }
    }

    drop(engine);
    emit_tick(app, &snap);
    tray::update(app, snap.state.as_ref());
    Ok(())
}

pub async fn run(app: AppHandle) {
    let mut interval = tokio::time::interval(std::time::Duration::from_secs(1));
    loop {
        interval.tick().await;
        if let Err(e) = tick_once(&app) {
            eprintln!("[tempo-pulse] engine tick error: {e}");
        }
    }
}

// ---------- 单元测试 ----------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{PulseState, Schedule, TimeBlock};

    fn states() -> Vec<PulseState> {
        vec![
            PulseState {
                id: "focus".into(),
                label: "认真工作".into(),
                emoji: None,
                color: "#f97316".into(),
                kind: StateKind::Focus,
                effects_enabled: true,
                effects: vec![],
            },
            PulseState {
                id: "rest".into(),
                label: "休息".into(),
                emoji: None,
                color: "#34d399".into(),
                kind: StateKind::Rest,
                effects_enabled: true,
                effects: vec![],
            },
        ]
    }

    fn schedule() -> Schedule {
        let block = |id: &str, start: &str, end: &str, state_id: &str| TimeBlock {
            id: id.into(),
            start: start.into(),
            end: end.into(),
            state_id: state_id.into(),
            note: None,
        };
        Schedule {
            id: "s1".into(),
            name: "工作日".into(),
            blocks: vec![
                block("b1", "09:00", "12:00", "focus"),
                block("b2", "12:00", "13:30", "rest"),
                block("b3", "13:30", "18:00", "focus"),
            ],
            active_days: vec![1, 2, 3, 4, 5],
        }
    }

    /// 上午一个块、下午一个块，中间 4 小时空闲
    fn gap_schedule() -> Schedule {
        let mut s = schedule();
        s.blocks[1] = TimeBlock {
            id: "g2".into(),
            start: "16:00".into(),
            end: "17:00".into(),
            state_id: "rest".into(),
            note: None,
        };
        s.blocks.truncate(2);
        s
    }

    fn t(h: u32, m: u32, s: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, s).unwrap()
    }

    // 2026-08-28 是周五（工作日）
    fn friday() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 8, 28).unwrap()
    }

    fn sunday() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 8, 30).unwrap()
    }

    #[test]
    fn parse_hhmm_valid() {
        assert_eq!(parse_hhmm("09:30"), Some(570));
        assert_eq!(parse_hhmm("24:00"), Some(1440));
        assert_eq!(parse_hhmm("24:01"), None);
        assert_eq!(parse_hhmm("9:5"), Some(545)); // 宽松解析
        assert_eq!(parse_hhmm("abc"), None);
    }

    #[test]
    fn inside_block() {
        let snap = compute_snapshot(
            &[schedule()],
            &states(),
            None,
            None,
            true,
            friday(),
            t(10, 30, 0),
            None,
        );
        assert_eq!(snap.block_id.as_deref(), Some("b1"));
        assert_eq!(snap.state.as_ref().unwrap().id, "focus");
        assert_eq!(snap.remaining_secs, 90 * 60);
        assert!((snap.progress - (90.0 / 180.0)).abs() < 1e-9);
        assert_eq!(snap.next_at.as_deref(), Some("12:00"));
        assert_eq!(snap.next_state_label.as_deref(), Some("休息"));
        assert!(!snap.is_idle);
    }

    #[test]
    fn block_boundary_start_inclusive_end_exclusive() {
        let s = &[schedule()];
        let st = states();
        // 12:00:00 恰好切到休息块
        let snap = compute_snapshot(s, &st, None, None, true, friday(), t(12, 0, 0), None);
        assert_eq!(snap.block_id.as_deref(), Some("b2"));
        // 13:30:00 恰好离开休息块
        let snap = compute_snapshot(s, &st, None, None, true, friday(), t(13, 30, 0), None);
        assert_eq!(snap.block_id.as_deref(), Some("b3"));
    }

    #[test]
    fn idle_counts_down_to_next_block() {
        let snap = compute_snapshot(
            &[schedule()],
            &states(),
            None,
            None,
            true,
            friday(),
            t(8, 0, 0),
            None,
        );
        assert!(snap.is_idle);
        assert_eq!(snap.block_id, None);
        assert_eq!(snap.next_at.as_deref(), Some("09:00"));
        assert_eq!(snap.remaining_secs, 3600);
    }

    #[test]
    fn skipped_block_becomes_idle() {
        let sk = Skipped { block_id: "b1".into(), date: friday() };
        let snap = compute_snapshot(
            &[schedule()],
            &states(),
            None,
            None,
            true,
            friday(),
            t(10, 0, 0),
            Some(&sk),
        );
        assert!(snap.is_idle);
        assert_eq!(snap.state, None);
        // 快照仍带块信息（剩余时间照常计算）
        assert_eq!(snap.block_id.as_deref(), Some("b1"));
        // 跨天后跳过失效
        let snap2 = compute_snapshot(
            &[schedule()],
            &states(),
            None,
            None,
            true,
            NaiveDate::from_ymd_opt(2026, 8, 21).unwrap(), // 上周五
            t(10, 0, 0),
            Some(&sk),
        );
        assert!(!snap2.is_idle);
    }

    #[test]
    fn schedule_picked_by_weekday() {
        // 周日无匹配（周末模板在另一个数组里才会命中）
        let snap = compute_snapshot(&[schedule()], &states(), None, None, true, sunday(), t(10, 0, 0), None);
        assert!(snap.is_idle);
        assert_eq!(snap.schedule_name, None);
    }

    #[test]
    fn overlap_prefers_latest_start() {
        let mut s = schedule();
        s.blocks.push(TimeBlock {
            id: "b4".into(),
            start: "11:00".into(),
            end: "11:45".into(),
            state_id: "rest".into(),
            note: None,
        });
        let snap = compute_snapshot(&[s], &states(), None, None, true, friday(), t(11, 20, 0), None);
        assert_eq!(snap.block_id.as_deref(), Some("b4"));
    }

    // ---------- 法定工作日 ----------

    fn legal() -> LegalDaysSettings {
        LegalDaysSettings {
            enabled: true,
            // 2026-05-01（周五）为法定假日，2026-05-09（周六）为补班日
            holidays: vec!["2026-05-01".into(), "2026-05-02".into()],
            workdays: vec!["2026-05-09".into()],
            auto_update: true,
            last_updated: None,
        }
    }

    fn workday_and_restday_schedules() -> Vec<Schedule> {
        let work = schedule(); // [1-5] 有块
        let rest = Schedule {
            id: "s2".into(),
            name: "周末".into(),
            blocks: vec![],
            active_days: vec![6, 7],
        };
        vec![work, rest]
    }

    #[test]
    fn effective_weekday_mapping() {
        let may1 = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap(); // 周五·法定假日
        let may9 = NaiveDate::from_ymd_opt(2026, 5, 9).unwrap(); // 周六·补班
        let may4 = NaiveDate::from_ymd_opt(2026, 5, 4).unwrap(); // 周一·普通
        assert_eq!(effective_weekday(may1, Some(&legal()), None), 6);
        assert_eq!(effective_weekday(may9, Some(&legal()), None), 1);
        assert_eq!(effective_weekday(may4, Some(&legal()), None), 1);
        // 关闭后按真实周几
        let off = LegalDaysSettings { enabled: false, ..legal() };
        assert_eq!(effective_weekday(may1, Some(&off), None), 5);
        assert_eq!(effective_weekday(may1, None, None), 5);
    }

    #[test]
    fn statutory_holiday_hits_restday_schedule() {
        let s = workday_and_restday_schedules();
        let may1 = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
        let snap = compute_snapshot(&s, &states(), Some(&legal()), None, true, may1, t(10, 0, 0), None);
        assert_eq!(snap.schedule_name.as_deref(), Some("周末"));
        assert!(snap.is_idle);
    }

    #[test]
    fn makeup_workday_hits_workday_schedule() {
        let s = workday_and_restday_schedules();
        let may9 = NaiveDate::from_ymd_opt(2026, 5, 9).unwrap();
        let snap = compute_snapshot(&s, &states(), Some(&legal()), None, true, may9, t(10, 0, 0), None);
        assert_eq!(snap.schedule_name.as_deref(), Some("工作日"));
        assert_eq!(snap.block_id.as_deref(), Some("b1"));
    }

    #[test]
    fn builtin_holiday_cn_data_parses() {
        // 内置 2026 数据：33 天假期 + 6 天补班（与国务院通知一致）
        let store = HolidayStore::load(std::path::Path::new("/nonexistent"));
        let y = store.years.get(&2026).expect("内置 2026 数据应存在");
        assert_eq!(y.off_days.len(), 33);
        assert_eq!(y.work_days.len(), 6);
        assert!(y.off_days.contains(&"2026-10-01".to_string()));
        assert!(y.work_days.contains(&"2026-10-10".to_string()));
    }

    #[test]
    fn effective_weekday_uses_holiday_store() {
        let store = HolidayStore::load(std::path::Path::new("/nonexistent"));
        let on = LegalDaysSettings { enabled: true, holidays: vec![], workdays: vec![], auto_update: true, last_updated: None };
        // 国庆 10-01（周四）→ 休息日档；补班 10-10（周六）→ 工作日档
        let oct1 = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
        let oct10 = NaiveDate::from_ymd_opt(2026, 10, 10).unwrap();
        let oct12 = NaiveDate::from_ymd_opt(2026, 10, 12).unwrap(); // 普通周一
        assert_eq!(effective_weekday(oct1, Some(&on), Some(&store)), 6);
        assert_eq!(effective_weekday(oct10, Some(&on), Some(&store)), 1);
        assert_eq!(effective_weekday(oct12, Some(&on), Some(&store)), 1);
        // 手动补充优先于自动数据（把普通周一标为假）
        let manual = LegalDaysSettings { enabled: true, holidays: vec!["2026-10-12".into()], workdays: vec![], auto_update: true, last_updated: None };
        assert_eq!(effective_weekday(oct12, Some(&manual), Some(&store)), 6);
    }

    #[test]
    fn stopped_snapshot_is_zeroed() {
        let snap = compute_snapshot(
            &[schedule()],
            &states(),
            None,
            None,
            false,
            friday(),
            t(10, 30, 0),
            None,
        );
        assert!(!snap.running);
        assert!(snap.is_idle);
        assert_eq!(snap.state, None);
        assert_eq!(snap.block_id, None);
        assert_eq!(snap.remaining_secs, 0);
        assert_eq!(snap.schedule_name, None);
    }

    #[test]
    fn legal_disabled_uses_real_weekday() {
        let off = LegalDaysSettings { enabled: false, ..legal() };
        let s = workday_and_restday_schedules();
        let may1 = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap(); // 周五
        let snap = compute_snapshot(&s, &states(), Some(&off), None, true, may1, t(10, 0, 0), None);
        assert_eq!(snap.schedule_name.as_deref(), Some("工作日"));
        assert!(!snap.is_idle);
    }

    // ---------- 块切换与特效触发（detect_block_switch） ----------

    #[test]
    fn first_frame_after_startup_is_not_time_driven() {
        // 应用启动时正处某个块内：引擎记忆为空，第一帧虽判定为「切换」，
        // 但 from=None 且 time_driven=false，前端不播特效
        let s = &[schedule()];
        let st = states();
        let mut engine = EngineState::default();
        let snap = compute_snapshot(s, &st, None, None, true, friday(), t(10, 0, 0), None);
        let (from, time_driven) = detect_block_switch(&mut engine, &snap).unwrap();
        assert_eq!(from, None);
        assert!(!time_driven);
    }

    #[test]
    fn first_frame_after_restart_is_not_time_driven() {
        // 停止 → 开始会 reset：同样 from=None 且 time_driven=false，
        // 用户是自己按的开始，不算「时间到了进入该状态块」
        let s = &[schedule()];
        let st = states();
        let mut engine = EngineState::default();
        let snap = compute_snapshot(s, &st, None, None, true, friday(), t(10, 0, 0), None);
        let _ = detect_block_switch(&mut engine, &snap);
        engine.reset();
        let (from, time_driven) = detect_block_switch(&mut engine, &snap).unwrap();
        assert_eq!(from, None);
        assert!(!time_driven);
    }

    #[test]
    fn real_switch_carries_previous_state_and_time_driven() {
        // 时间推进的真实切换（12:00 专注 → 休息）：from 是上一个状态、time_driven=true
        let s = &[schedule()];
        let st = states();
        let mut engine = EngineState::default();
        let first = compute_snapshot(s, &st, None, None, true, friday(), t(11, 0, 0), None);
        detect_block_switch(&mut engine, &first);
        let next = compute_snapshot(s, &st, None, None, true, friday(), t(12, 0, 0), None);
        let (from, time_driven) = detect_block_switch(&mut engine, &next).unwrap();
        assert_eq!(from.as_ref().unwrap().id, "focus");
        assert!(time_driven);
    }

    #[test]
    fn entry_after_idle_gap_is_time_driven() {
        // 空闲段结束进入块（16:00）：from=None（之前是空闲）但 time_driven=true，
        // 是时间到了的「进入该状态块」，前端照播特效——只看 from 会误杀这类切换
        let s = &[gap_schedule()];
        let st = states();
        let mut engine = EngineState::default();
        let in_block = compute_snapshot(s, &st, None, None, true, friday(), t(9, 30, 0), None);
        detect_block_switch(&mut engine, &in_block); // 启动首帧，不播特效
        let idle = compute_snapshot(s, &st, None, None, true, friday(), t(12, 30, 0), None);
        let (from, time_driven) = detect_block_switch(&mut engine, &idle).unwrap();
        assert_eq!(from.as_ref().unwrap().id, "focus"); // 块结束 → 空闲
        assert!(time_driven);
        let still_idle = compute_snapshot(s, &st, None, None, true, friday(), t(15, 0, 0), None);
        assert!(detect_block_switch(&mut engine, &still_idle).is_none());
        let entered = compute_snapshot(s, &st, None, None, true, friday(), t(16, 0, 0), None);
        let (from, time_driven) = detect_block_switch(&mut engine, &entered).unwrap();
        assert_eq!(from, None);
        assert!(time_driven);
    }

    // ---------- 番茄钟模式状态机测试 ----------

    #[test]
    fn pomodoro_full_cycle_focus_short_and_long_break() {
        let cfg = PomodoroSettings {
            focus_mins: 1,
            short_break_mins: 1,
            long_break_mins: 2,
            long_break_interval: 2,
            auto_advance: true,
            ..PomodoroSettings::default()
        };
        let mut rt = PomodoroRuntime::default();
        let d = friday();
        rt.ensure_initialized(&cfg, d);
        assert_eq!(rt.phase, PomodoroPhase::Focus);
        assert_eq!(rt.round, 1);

        // 第 1 轮专注走完 60 秒 -> 短休息
        for _ in 0..60 {
            rt.tick_one_sec(&cfg, d);
        }
        assert_eq!(rt.phase, PomodoroPhase::ShortBreak);
        assert_eq!(rt.completed_today, 1);
        assert_eq!(rt.round, 1);

        // 短休息走完 -> 第 2 轮专注
        for _ in 0..60 {
            rt.tick_one_sec(&cfg, d);
        }
        assert_eq!(rt.phase, PomodoroPhase::Focus);
        assert_eq!(rt.round, 2);

        // 第 2 轮专注走完 -> 长休息（interval = 2）
        for _ in 0..60 {
            rt.tick_one_sec(&cfg, d);
        }
        assert_eq!(rt.phase, PomodoroPhase::LongBreak);
        assert_eq!(rt.completed_today, 2);
        assert_eq!(rt.remaining_secs, 120);

        // 长休息走完 -> 回到第 1 轮专注
        for _ in 0..120 {
            rt.tick_one_sec(&cfg, d);
        }
        assert_eq!(rt.phase, PomodoroPhase::Focus);
        assert_eq!(rt.round, 1);
    }

    #[test]
    fn pomodoro_manual_mode_waits_for_confirmation() {
        let cfg = PomodoroSettings {
            focus_mins: 1,
            short_break_mins: 1,
            auto_advance: false,
            ..PomodoroSettings::default()
        };
        let mut rt = PomodoroRuntime::default();
        let d = friday();
        rt.ensure_initialized(&cfg, d);
        let mut finished = None;
        for _ in 0..60 {
            finished = rt.tick_one_sec(&cfg, d);
        }
        assert_eq!(finished, Some(PomodoroPhase::Focus));
        assert!(rt.waiting_next);
        assert!(rt.paused);
        assert_eq!(rt.phase, PomodoroPhase::ShortBreak);
        // 等待期间不扣秒
        let before = rt.remaining_secs;
        rt.tick_one_sec(&cfg, d);
        assert_eq!(rt.remaining_secs, before);

        // 手动点开始下一段后恢复倒计时
        rt.start_next(&cfg, d);
        assert!(!rt.waiting_next);
        assert!(!rt.paused);
        rt.tick_one_sec(&cfg, d);
        assert_eq!(rt.remaining_secs, before - 1);
    }

    #[test]
    fn pomodoro_skip_does_not_increment_completed_and_pause_freezes() {
        let cfg = PomodoroSettings::default();
        let mut rt = PomodoroRuntime::default();
        let d = friday();
        rt.ensure_initialized(&cfg, d);
        rt.paused = true;
        let rem = rt.remaining_secs;
        rt.tick_one_sec(&cfg, d);
        assert_eq!(rt.remaining_secs, rem);

        rt.skip_phase(&cfg, d);
        assert_eq!(rt.phase, PomodoroPhase::ShortBreak);
        assert_eq!(rt.completed_today, 0);
        assert!(!rt.paused);
    }
}
