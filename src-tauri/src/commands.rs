//! 前端可调用的命令。写操作统一走 persist_and_broadcast：
//! 落盘 → 广播 config-changed → 立即推一次 tick，保证所有窗口一致。

use crate::engine::{self, Skipped};
use crate::model::{
    self, AppConfig, PomodoroSettings, PulseState, Schedule, Settings, StateKind, TimerMode,
};
use crate::state::AppState;
use crate::windows;
use chrono::Local;
use tauri::{AppHandle, Emitter, Manager};

#[tauri::command]
pub fn get_config(app: AppHandle) -> AppConfig {
    app.state::<AppState>().config.read().unwrap().clone()
}

#[tauri::command]
pub fn get_snapshot(app: AppHandle) -> engine::PulseSnapshot {
    engine::current_snapshot(&app)
}

#[tauri::command]
pub fn save_states(app: AppHandle, states: Vec<PulseState>) -> Result<(), String> {
    {
        let st = app.state::<AppState>();
        let mut cfg = st.config.write().unwrap();
        cfg.states = states;
        model::save(&st.config_path, &cfg).map_err(|e| e.to_string())?;
    }
    broadcast_config(&app);
    Ok(())
}

#[tauri::command]
pub fn save_schedules(app: AppHandle, schedules: Vec<Schedule>) -> Result<(), String> {
    {
        let st = app.state::<AppState>();
        let mut cfg = st.config.write().unwrap();
        cfg.schedules = schedules;
        model::save(&st.config_path, &cfg).map_err(|e| e.to_string())?;
    }
    broadcast_config(&app);
    Ok(())
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    let autostart = settings.autostart;
    let mini_visible = settings.mini.visible;
    {
        let st = app.state::<AppState>();
        let mut cfg = st.config.write().unwrap();
        // 迷你窗位置、计时模式与番茄钟配置有各自独立通道，防止设置页旧副本覆盖
        let (px, py) = (cfg.settings.mini.x, cfg.settings.mini.y);
        let mode = cfg.settings.mode;
        let pomodoro = cfg.settings.pomodoro.clone();
        cfg.settings = settings;
        cfg.settings.mini.x = px;
        cfg.settings.mini.y = py;
        cfg.settings.mode = mode;
        cfg.settings.pomodoro = pomodoro;
        model::save(&st.config_path, &cfg).map_err(|e| e.to_string())?;
    }

    use tauri_plugin_autostart::ManagerExt;
    if let Err(e) = if autostart {
        app.autolaunch().enable()
    } else {
        app.autolaunch().disable()
    } {
        eprintln!("[tempo-pulse] 设置自启失败: {e}");
    }

    windows::set_mini_visible(&app, mini_visible);
    broadcast_config(&app);
    Ok(())
}

#[tauri::command]
pub fn set_mini_visible(app: AppHandle, visible: bool) {
    windows::set_mini_visible(&app, visible);
    broadcast_config(&app);
}

#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    windows::show_main(&app);
}

/// 主窗震动（自定义状态特效）：正弦衰减抖动后精确复位。
/// duration_ms / amplitude 由调用方传入（第一版固定档 600ms / 6px 在播放器侧决定）；
/// 命令在震动完全结束并复位后才返回，保证多个特效依次播放。
#[tauri::command]
pub async fn shake_main_window(
    app: AppHandle,
    duration_ms: u64,
    amplitude: f64,
) -> Result<(), String> {
    if duration_ms == 0 || !amplitude.is_finite() || amplitude <= 0.0 {
        return Ok(());
    }
    let win = app
        .get_webview_window(windows::MAIN)
        .ok_or_else(|| "主窗不存在".to_string())?;
    // 全屏状态下位移窗口无意义，直接跳过
    if win.is_fullscreen().unwrap_or(false) {
        return Ok(());
    }
    let origin = win
        .outer_position()
        .map_err(|e| format!("读取主窗位置失败: {e}"))?;
    tauri::async_runtime::spawn_blocking(move || {
        windows::shake_main(&win, origin, duration_ms, amplitude);
    })
    .await
    .map_err(|e| format!("震动线程异常退出: {e}"))
}

/// 打开配置目录（用户可手动修正法定节假日/调休数据）
#[tauri::command]
pub fn open_config_dir(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// 打开摸鱼网页入口（微信读书/小红书）：窗口已存在则聚焦复用，不存在则创建。
/// 站点白名单在 windows::WEB_ENTRIES，前端传不了任意地址；
/// 远程窗口不进 capabilities，零 Tauri IPC 权限。
#[tauri::command]
pub fn open_web_entry(app: AppHandle, id: String) -> Result<(), String> {
    windows::open_web_entry(&app, &id)
}

/// 打开摸鱼小游戏窗口（摸鱼突击）：支持迷你小窗（288×186）与标准大窗（960×576）。
/// 已开则同步模式并聚焦复用，关闭即销毁，不进「关闭转隐藏」。
#[tauri::command]
pub fn toggle_game(app: AppHandle, mini: Option<bool>) -> Result<(), String> {
    windows::open_game(&app, mini.unwrap_or(true)).map_err(|e| e.to_string())
}

/// 局内切换游戏窗口尺寸（迷你小窗 ↔ 标准大窗），不丢当前局进度
#[tauri::command]
pub fn set_game_window_mode(
    app: AppHandle,
    mini: bool,
    pin_on_mini: Option<bool>,
) -> Result<(), String> {
    windows::set_game_window_mode(&app, mini, pin_on_mini.unwrap_or(true))
}

/// 切换游戏窗口置顶状态
#[tauri::command]
pub fn set_game_always_on_top(app: AppHandle, on_top: bool) -> Result<(), String> {
    windows::set_game_always_on_top(&app, on_top)
}

/// 游戏资源目录（应用数据目录 game/：BGM 与主角替换图都放这里）
fn game_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| e.to_string())?
        .join("game");
    std::fs::create_dir_all(dir.join("hero")).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// 打开游戏资源目录（用户往里放 bgm.mp3/bgm.wav 和 hero/*.png）
#[tauri::command]
pub fn open_game_dir(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = game_dir(&app)?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// 探测游戏用户资源：BGM（bgm.mp3/bgm.m4a/bgm.wav）、自定义背景（bg.png/jpg/webp）
/// 与主角各状态图的绝对路径，没有的返回 null，前端 convertFileSrc 后加载并按需像素化。
#[tauri::command]
pub fn get_game_assets(app: AppHandle) -> Result<serde_json::Value, String> {
    let dir = game_dir(&app)?;
    let bgm = ["bgm.mp3", "bgm.m4a", "bgm.wav"].iter().find_map(|f| {
        let p = dir.join(f);
        p.is_file().then(|| p.to_string_lossy().into_owned())
    });
    let bg = ["bg.png", "bg.jpg", "bg.jpeg", "bg.webp"].iter().find_map(|f| {
        let p = dir.join(f);
        p.is_file().then(|| p.to_string_lossy().into_owned())
    });
    let hero_states = ["idle", "run", "jump", "shoot", "hurt"];
    let hero: serde_json::Map<String, serde_json::Value> = hero_states
        .iter()
        .map(|s| {
            let p = dir.join("hero").join(format!("hero-{s}.png"));
            let v = if p.is_file() {
                serde_json::Value::String(p.to_string_lossy().into_owned())
            } else {
                serde_json::Value::Null
            };
            (s.to_string(), v)
        })
        .collect();
    Ok(serde_json::json!({ "bgm": bgm, "bg": bg, "hero": hero }))
}

/// 开始 / 停止节奏总开关：停止时引擎不计时。
/// 重新开始会重置切换记忆，当前块按「新进入」处理（在休息块内则立即弹休息屏）。
pub fn do_set_running(app: &AppHandle, running: bool) {
    let today = Local::now().date_naive();
    {
        let st = app.state::<AppState>();
        let (mode, pomo_cfg) = {
            let mut cfg = st.config.write().unwrap();
            cfg.settings.running = running;
            let _ = model::save(&st.config_path, &cfg);
            (cfg.settings.mode, cfg.settings.pomodoro.clone())
        };
        let mut g = st.engine.write().unwrap();
        g.reset();
        if mode == TimerMode::Pomodoro {
            g.pomodoro.ensure_initialized(&pomo_cfg, today);
            if running {
                g.pomodoro.paused = false;
                g.pomodoro.waiting_next = false;
            }
        }
    }
    if !running {
        windows::hide_rest(app);
        let _ = app.emit(crate::EV_REST_DISMISSED, ());
    }
    broadcast_config(app);
}

#[tauri::command]
pub fn set_running(app: AppHandle, running: bool) {
    do_set_running(&app, running);
}

/// 切换顶层计时模式（时间表 / 番茄钟完全平级）：安全收起休息屏并重置切换记忆
#[tauri::command]
pub fn set_timer_mode(app: AppHandle, mode: TimerMode) -> Result<(), String> {
    let today = Local::now().date_naive();
    {
        let st = app.state::<AppState>();
        let pomo_cfg = {
            let mut cfg = st.config.write().unwrap();
            cfg.settings.mode = mode;
            model::save(&st.config_path, &cfg)?;
            cfg.settings.pomodoro.clone()
        };
        let mut g = st.engine.write().unwrap();
        g.reset();
        if mode == TimerMode::Pomodoro {
            g.pomodoro.ensure_initialized(&pomo_cfg, today);
        }
    }
    windows::hide_rest(&app);
    let _ = app.emit(crate::EV_REST_DISMISSED, ());
    broadcast_config(&app);
    Ok(())
}

/// 保存番茄钟可配置参数（各阶段时长、长休间隔、绑定状态、是否自动进入下一段）
#[tauri::command]
pub fn save_pomodoro_settings(app: AppHandle, pomodoro: PomodoroSettings) -> Result<(), String> {
    if pomodoro.focus_mins == 0 || pomodoro.focus_mins > 180 {
        return Err("专注时长需在 1 ~ 180 分钟之间".into());
    }
    if pomodoro.short_break_mins == 0 || pomodoro.short_break_mins > 60 {
        return Err("短休息时长需在 1 ~ 60 分钟之间".into());
    }
    if pomodoro.long_break_mins == 0 || pomodoro.long_break_mins > 120 {
        return Err("长休息时长需在 1 ~ 120 分钟之间".into());
    }
    if pomodoro.long_break_interval == 0 || pomodoro.long_break_interval > 12 {
        return Err("长休息间隔轮数需在 1 ~ 12 轮之间".into());
    }
    let today = Local::now().date_naive();
    {
        let st = app.state::<AppState>();
        let running = {
            let mut cfg = st.config.write().unwrap();
            cfg.settings.pomodoro = pomodoro.clone();
            model::save(&st.config_path, &cfg)?;
            cfg.settings.running
        };
        let mut g = st.engine.write().unwrap();
        g.pomodoro.sync_config(&pomodoro, running, today);
    }
    broadcast_config(&app);
    Ok(())
}

/// 番茄钟控制动作：start / pause / resume / next / skip / reset / reset_all
#[tauri::command]
pub fn pomodoro_action(app: AppHandle, action: String) -> Result<(), String> {
    let today = Local::now().date_naive();
    let mut need_broadcast_config = false;
    let mut hide_rest_now = false;
    {
        let st = app.state::<AppState>();
        let (pomo_cfg, mut running) = {
            let cfg = st.config.read().unwrap();
            (cfg.settings.pomodoro.clone(), cfg.settings.running)
        };
        let mut g = st.engine.write().unwrap();
        g.pomodoro.ensure_initialized(&pomo_cfg, today);

        match action.as_str() {
            "start" | "resume" | "next" => {
                if action == "next" {
                    g.pomodoro.start_next(&pomo_cfg, today);
                } else {
                    g.pomodoro.paused = false;
                    g.pomodoro.waiting_next = false;
                }
                if !running {
                    drop(g);
                    let mut cfg = st.config.write().unwrap();
                    cfg.settings.mode = TimerMode::Pomodoro;
                    cfg.settings.running = true;
                    model::save(&st.config_path, &cfg)?;
                    running = true;
                    need_broadcast_config = true;
                }
            }
            "pause" => {
                g.pomodoro.paused = true;
            }
            "skip" => {
                g.pomodoro.skip_phase(&pomo_cfg, today);
                hide_rest_now = true;
            }
            "reset" => {
                g.pomodoro.reset_current(&pomo_cfg, today);
                hide_rest_now = true;
            }
            "reset_all" => {
                g.pomodoro.reset_all(&pomo_cfg, today);
                hide_rest_now = true;
            }
            other => return Err(format!("不支持的番茄钟动作：{other}")),
        }
        let _ = running;
    }

    if hide_rest_now {
        windows::hide_rest(&app);
        let _ = app.emit(crate::EV_REST_DISMISSED, ());
    }
    if need_broadcast_config {
        broadcast_config(&app);
    } else {
        let fresh = engine::current_snapshot(&app);
        engine::emit_tick(&app, &fresh);
        crate::tray::update(&app, fresh.state.as_ref());
    }
    Ok(())
}

/// 更新番茄钟当前专注任务备注（复用 blockNote 展示在顶栏、迷你窗和休息屏）
#[tauri::command]
pub fn set_pomodoro_note(app: AppHandle, note: Option<String>) {
    {
        let st = app.state::<AppState>();
        let mut g = st.engine.write().unwrap();
        let cleaned = note.and_then(|s| {
            let trimmed = s.trim().to_string();
            if trimmed.is_empty() { None } else { Some(trimmed) }
        });
        g.pomodoro.note = cleaned;
    }
    let fresh = engine::current_snapshot(&app);
    engine::emit_tick(&app, &fresh);
}

/// 跳过当前时间块（时间表模式）或跳过当前番茄阶段（番茄钟模式）。
/// 托盘菜单与命令共用。
pub fn do_skip(app: &AppHandle) {
    let snap = engine::current_snapshot(app);
    let was_rest = snap
        .state
        .as_ref()
        .map(|s| s.kind == StateKind::Rest)
        .unwrap_or(false);

    if snap.mode == TimerMode::Pomodoro {
        let today = Local::now().date_naive();
        let st = app.state::<AppState>();
        let pomo_cfg = st.config.read().unwrap().settings.pomodoro.clone();
        let mut g = st.engine.write().unwrap();
        g.pomodoro.skip_phase(&pomo_cfg, today);
        g.rest_dismissed_block = None;
    } else {
        let Some(block_id) = snap.block_id.clone() else {
            return;
        };
        let st = app.state::<AppState>();
        let mut g = st.engine.write().unwrap();
        g.skipped = Some(Skipped { block_id, date: Local::now().date_naive() });
        g.rest_dismissed_block = None;
    }

    if was_rest {
        windows::hide_rest(app);
        let _ = app.emit(crate::EV_REST_DISMISSED, ());
    }
    let fresh = engine::current_snapshot(app);
    engine::emit_tick(app, &fresh);
    crate::tray::update(app, fresh.state.as_ref());
}

#[tauri::command]
pub fn skip_current_block(app: AppHandle) {
    do_skip(&app);
}

/// 关掉休息屏但不跳过休息（该块内不再弹出）
#[tauri::command]
pub fn dismiss_rest_screen(app: AppHandle) {
    let snap = engine::current_snapshot(&app);
    {
        let st = app.state::<AppState>();
        let mut g = st.engine.write().unwrap();
        if let Some(id) = snap.block_id.clone() {
            g.rest_dismissed_block = Some(id);
        }
    }
    windows::hide_rest(&app);
    let _ = app.emit(crate::EV_REST_DISMISSED, ());
}

/// 保存休息屏背景图（dataURL），返回资产绝对路径（前端 convertFileSrc 加载）
#[tauri::command]
pub fn save_rest_bg_image(app: AppHandle, data_url: String) -> Result<String, String> {
    use base64::Engine;
    let (_, b64) = data_url.split_once(',').ok_or("无效的 dataURL")?;
    let meta = data_url.split(',').next().unwrap_or_default();
    let mime = meta
        .strip_prefix("data:")
        .and_then(|m| m.split(';').next())
        .unwrap_or("");
    let ext = match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        _ => return Err(format!("不支持的图片格式: {mime}")),
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|e| e.to_string())?;

    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // 清掉旧背景
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("rest-bg.") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let path = dir.join(format!("rest-bg.{ext}"));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

/// 节假日数据概况（供设置页展示）
#[tauri::command]
pub fn get_holiday_info(app: AppHandle) -> serde_json::Value {
    let st = app.state::<AppState>();
    let store = st.holidays.read().unwrap();
    let last_updated = st.config.read().unwrap().settings.legal_days.last_updated.clone();
    serde_json::json!({
        "years": store.year_list(),
        "lastUpdated": last_updated,
    })
}

/// 手动触发节假日数据检查更新，返回结果文案
#[tauri::command]
pub async fn check_holiday_update(app: AppHandle) -> Result<String, String> {
    crate::holidays::check_update(&app).await
}

pub(crate) fn broadcast_config(app: &AppHandle) {
    let cfg = {
        let st = app.state::<AppState>();
        let cfg = st.config.read().unwrap().clone();
        let _ = model::save(&st.config_path, &cfg);
        cfg
    };
    let _ = app.emit(crate::EV_CONFIG_CHANGED, &cfg);
    let snap = engine::current_snapshot(app);
    engine::emit_tick(app, &snap);
}
