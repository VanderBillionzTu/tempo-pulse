//! 窗口生命周期管理：主窗（配置声明）/ 迷你悬浮窗 / 休息屏 / 游戏窗 / 摸鱼网页窗。
//! 迷你窗与休息屏在启动时按配置创建，游戏窗与网页窗按需创建、关闭即销毁。

use crate::state::AppState;
use tauri::{
    webview::NewWindowResponse, AppHandle, Manager, PhysicalPosition, WebviewUrl,
    WebviewWindowBuilder,
};

pub const MAIN: &str = "main";
pub const MINI: &str = "mini";
pub const REST: &str = "rest";
pub const GAME: &str = "game";

const MINI_W: f64 = 232.0;
const MINI_H: f64 = 72.0;

/// 游戏标准大窗：顶部 36px 自绘顶栏 + 下方 960×540 纯画布（480×270 整数两倍）
const GAME_W: f64 = 960.0;
const GAME_H: f64 = 576.0;

/// 游戏迷你摸鱼小窗（300px 以内）：顶部 24px 精简顶栏 + 下方 288×162 纯画布（16:9）
const GAME_MINI_W: f64 = 288.0;
const GAME_MINI_H: f64 = 186.0;

const REST_FULL_W: f64 = 900.0;
const REST_FULL_H: f64 = 640.0;
const REST_WIN_W: f64 = 380.0;
const REST_WIN_H: f64 = 520.0;

/// 摸鱼网页入口白名单：id 由前端传入，URL 只能来自这张表。
/// 远程窗口的 label 不写进任何 capability，页面拿不到 Tauri IPC 权限。
#[derive(Debug)]
pub struct WebEntry {
    pub id: &'static str,
    /// Tauri 窗口 label（web- 前缀区分于本地窗口）
    pub label: &'static str,
    /// 窗口标题栏显示的站点名
    pub title: &'static str,
    pub url: &'static str,
}

const WEB_W: f64 = 1200.0;
const WEB_H: f64 = 800.0;

pub const WEB_ENTRIES: &[WebEntry] = &[
    WebEntry {
        id: "weread",
        label: "web-weread",
        title: "微信读书",
        url: "https://weread.qq.com/",
    },
    WebEntry {
        id: "xhs",
        label: "web-xhs",
        title: "小红书",
        url: "https://www.xiaohongshu.com/",
    },
];

/// 迷你窗悬浮行为：置顶 + macOS 跨 Space 常驻
fn apply_mini_float(win: &tauri::WebviewWindow, on: bool) {
    let _ = win.set_always_on_top(on);
    let _ = win.set_visible_on_all_workspaces(on);
}

pub fn create_mini(app: &AppHandle) -> tauri::Result<()> {
    let st = app.state::<AppState>();
    let (saved_x, saved_y, visible, always_visible) = {
        let cfg = st.config.read().unwrap();
        let m = &cfg.settings.mini;
        (m.x, m.y, m.visible, m.always_visible)
    };

    #[allow(unused_mut)]
    let mut builder = WebviewWindowBuilder::new(
        app,
        MINI,
        WebviewUrl::App("mini.html".into()),
    )
    .title("Tempo Pulse Mini")
    .inner_size(MINI_W, MINI_H)
    .decorations(false)
    .shadow(false)
    .transparent(true)
    .resizable(false)
    .maximizable(false)
    .always_on_top(true)
    .accept_first_mouse(true)
    .visible(visible);

    // macOS 上 skip_taskbar 会把整个应用藏出 Dock（含主窗），只对 Win/Linux 生效
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder.skip_taskbar(true);
    }

    let win = builder.build()?;

    apply_mini_float(&win, always_visible);

    // 保存过位置则物理坐标精确还原；否则默认贴主屏右上角
    match (saved_x, saved_y) {
        (Some(x), Some(y)) => {
            win.set_position(PhysicalPosition::new(x as i32, y as i32))?;
        }
        _ => {
            if let Ok(Some(monitor)) = app.primary_monitor() {
                let sf = monitor.scale_factor();
                let phys_w = (MINI_W * sf) as i32;
                let mx = monitor.position().x;
                let my = monitor.position().y;
                let mw = monitor.size().width as i32;
                win.set_position(PhysicalPosition::new(mx + mw - phys_w - 16, my + 48))?;
            }
        }
    }
    Ok(())
}

pub fn create_rest(app: &AppHandle) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, REST, WebviewUrl::App("rest.html".into()))
        .title("休息一下")
        .inner_size(REST_FULL_W, REST_FULL_H)
        .decorations(false)
        .shadow(false)
        .transparent(true)
        .resizable(true)
        .always_on_top(true)
        .accept_first_mouse(true)
        .visible(false)
        .build()?;
    Ok(())
}

/// 打开游戏窗口（摸鱼突击）：支持迷你小窗（288×186，默认置顶）与标准大窗（960×576）。
/// 窗口已存在时同步目标尺寸并取消最小化、聚焦复用；关闭即销毁。
pub fn open_game(app: &AppHandle, mini: bool) -> tauri::Result<()> {
    let (w, h) = if mini {
        (GAME_MINI_W, GAME_MINI_H)
    } else {
        (GAME_W, GAME_H)
    };
    if let Some(win) = app.get_webview_window(GAME) {
        let _ = win.set_size(tauri::LogicalSize::new(w, h));
        let _ = win.set_always_on_top(mini);
        let _ = win.unminimize();
        win.show()?;
        win.set_focus()?;
        return Ok(());
    }
    let url = if mini {
        "game.html?mode=mini"
    } else {
        "game.html?mode=full"
    };
    let win = WebviewWindowBuilder::new(app, GAME, WebviewUrl::App(url.into()))
        .title("摸鱼突击")
        .inner_size(w, h)
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .always_on_top(mini)
        .accept_first_mouse(true)
        .center()
        .build()?;
    // 迷你小窗默认贴主屏右下角，减少视觉存在感
    if mini {
        if let Ok(Some(monitor)) = app.primary_monitor() {
            let sf = monitor.scale_factor();
            let phys_w = (GAME_MINI_W * sf) as i32;
            let phys_h = (GAME_MINI_H * sf) as i32;
            let mx = monitor.position().x;
            let my = monitor.position().y;
            let mw = monitor.size().width as i32;
            let mh = monitor.size().height as i32;
            let margin = (24.0 * sf) as i32;
            let _ = win.set_position(PhysicalPosition::new(
                mx + mw - phys_w - margin,
                my + mh - phys_h - (64.0 * sf) as i32,
            ));
        }
    }
    Ok(())
}

/// 局内切换游戏窗尺寸（迷你小窗 ↔ 标准大窗），保留游戏进度
pub fn set_game_window_mode(app: &AppHandle, mini: bool, pin_on_mini: bool) -> Result<(), String> {
    let win = app
        .get_webview_window(GAME)
        .ok_or_else(|| "游戏窗口未打开".to_string())?;
    let (w, h) = if mini {
        (GAME_MINI_W, GAME_MINI_H)
    } else {
        (GAME_W, GAME_H)
    };
    win.set_size(tauri::LogicalSize::new(w, h))
        .map_err(|e| e.to_string())?;
    let _ = win.set_always_on_top(mini && pin_on_mini);
    if !mini {
        let _ = win.center();
    }
    Ok(())
}

/// 切换游戏窗口置顶状态
pub fn set_game_always_on_top(app: &AppHandle, on_top: bool) -> Result<(), String> {
    let win = app
        .get_webview_window(GAME)
        .ok_or_else(|| "游戏窗口未打开".to_string())?;
    win.set_always_on_top(on_top).map_err(|e| e.to_string())
}

pub fn show_rest(app: &AppHandle) {
    let mode = {
        let st = app.state::<AppState>();
        let cfg = st.config.read().unwrap();
        cfg.settings.rest_screen.mode.clone()
    };
    if let Some(win) = app.get_webview_window(REST) {
        match mode.as_str() {
            "window" => {
                // 小窗模式：置顶弹出、可拖动
                let _ = win.set_fullscreen(false);
                let _ = win.set_size(tauri::LogicalSize::new(REST_WIN_W, REST_WIN_H));
                let _ = win.center();
            }
            _ => {
                // 全屏模式
                let _ = win.set_size(tauri::LogicalSize::new(REST_FULL_W, REST_FULL_H));
                let _ = win.set_fullscreen(true);
            }
        }
        let _ = win.show();
        let _ = win.set_focus();
    }
}

pub fn hide_rest(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(REST) {
        // 先隐藏再退全屏：若先退全屏，退出动画期间窗口会以
        // 无边框小窗形态短暂可见且无法拖动（用户误以为跳过失效）
        let _ = win.hide();
        let _ = win.set_fullscreen(false);
    }
}

pub fn set_mini_visible(app: &AppHandle, visible: bool) {
    if let Some(win) = app.get_webview_window(MINI) {
        let always_visible = {
            let st = app.state::<AppState>();
            let cfg = st.config.read().unwrap();
            cfg.settings.mini.always_visible
        };
        apply_mini_float(&win, always_visible);
        if visible {
            let _ = win.show();
            let _ = win.set_focus();
        } else {
            let _ = win.hide();
        }
    }
    let st = app.state::<AppState>();
    let mut cfg = st.config.write().unwrap();
    if cfg.settings.mini.visible != visible {
        cfg.settings.mini.visible = visible;
        let _ = crate::model::save(&st.config_path, &cfg);
    }
}

pub fn toggle_mini(app: &AppHandle) {
    let visible = app
        .get_webview_window(MINI)
        .map(|w| w.is_visible().unwrap_or(false))
        .unwrap_or(false);
    set_mini_visible(app, !visible);
}

/// 老板键（摸鱼掩护 ⌘⇧H）：有窗口可见 → 一键隐藏主窗+迷你窗+摸鱼网页窗+游戏窗；
/// 全隐藏 → 恢复。休息屏不受影响（休息是主动安排，不该被掩护掉）。
/// 网页窗/游戏窗的隐藏只有老板键这一条路径（关闭即销毁、创建即可见），
/// 所以恢复时把现存的窗口全部显示回来即可，无需另记隐藏清单。
pub fn boss_key(app: &AppHandle) {
    let visible = |label: &str| {
        app.get_webview_window(label)
            .map(|w| w.is_visible().unwrap_or(false))
            .unwrap_or(false)
    };
    let web_visible = WEB_ENTRIES.iter().any(|e| visible(e.label));

    if visible(MAIN) || visible(MINI) || visible(GAME) || web_visible {
        for label in [MAIN, MINI, GAME] {
            if let Some(w) = app.get_webview_window(label) {
                let _ = w.hide();
            }
        }
        for e in WEB_ENTRIES {
            if let Some(w) = app.get_webview_window(e.label) {
                let _ = w.hide();
            }
        }
    } else {
        if let Some(w) = app.get_webview_window(MAIN) {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
        // 迷你窗恢复遵循配置里的可见性
        let mini_should_show = {
            let st = app.state::<AppState>();
            let cfg = st.config.read().unwrap();
            cfg.settings.mini.visible
        };
        if mini_should_show {
            if let Some(w) = app.get_webview_window(MINI) {
                let _ = w.show();
            }
        }
        for e in WEB_ENTRIES {
            if let Some(w) = app.get_webview_window(e.label) {
                let _ = w.unminimize();
                let _ = w.show();
            }
        }
        if let Some(w) = app.get_webview_window(GAME) {
            let _ = w.unminimize();
            let _ = w.show();
        }
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(MAIN) {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

pub fn toggle_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(MAIN) {
        let focused = win.is_focused().unwrap_or(false);
        if focused {
            let _ = win.hide();
        } else {
            let _ = win.show();
            let _ = win.unminimize();
            let _ = win.set_focus();
        }
    }
}

/// 桌面端标准 User-Agent，避免远程网页因识别出默认内嵌 WebView 而降级或拦截
#[cfg(target_os = "macos")]
const DESKTOP_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";

#[cfg(not(target_os = "macos"))]
const DESKTOP_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

/// 注入到远程摸鱼窗口的轻量导航脚本：支持后退、前进与刷新快捷键，
/// 不接触任何 Tauri IPC，焦点在输入框时不拦截键盘操作。
const WEB_NAV_INIT_SCRIPT: &str = r#"
(function () {
  if (window.__tpNavBound) return;
  window.__tpNavBound = true;
  window.addEventListener('keydown', function (e) {
    var t = e.target;
    var tag = t && t.tagName ? t.tagName.toUpperCase() : '';
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || (t && t.isContentEditable)) {
      return;
    }
    var mod = e.metaKey || e.ctrlKey;
    if ((mod || e.altKey) && e.key === 'ArrowLeft') {
      e.preventDefault();
      window.history.back();
    } else if ((mod || e.altKey) && e.key === 'ArrowRight') {
      e.preventDefault();
      window.history.forward();
    } else if ((mod && (e.key === 'r' || e.key === 'R')) || e.key === 'F5') {
      e.preventDefault();
      window.location.reload();
    }
  }, true);
})();
"#;

/// 白名单检索：查不到返回错误，不让命令层崩溃
fn find_web_entry(id: &str) -> Result<&'static WebEntry, String> {
    WEB_ENTRIES
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| format!("未登记的网页入口 id：{id}"))
}

/// 打开摸鱼网页窗口：该 label 的窗口已存在则取消最小化并聚焦复用，
/// 不存在则按白名单创建（1200×800 居中、常规标题栏、不置顶）。
/// 拦截 target="_blank" 与 window.open，改为当前窗口直接跳转，避免新标签页点击无反应。
/// Cookie 留在应用自己的 WebView profile 里，登录一次下次免登。
/// 关闭走系统默认销毁，不进「关闭转隐藏」（lib.rs 只拦 MAIN/MINI/REST）。
pub fn open_web_entry(app: &AppHandle, id: &str) -> Result<(), String> {
    let entry = find_web_entry(id)?;
    if let Some(win) = app.get_webview_window(entry.label) {
        let _ = win.unminimize();
        win.show().map_err(|e| e.to_string())?;
        win.set_focus().map_err(|e| e.to_string())?;
        return Ok(());
    }
    let parsed_url: tauri::Url = entry
        .url
        .parse()
        .map_err(|e| format!("入口 URL 无法解析: {e}"))?;
    let app_handle = app.clone();
    let label = entry.label;

    WebviewWindowBuilder::new(app, entry.label, WebviewUrl::External(parsed_url))
        .title(entry.title)
        .inner_size(WEB_W, WEB_H)
        .center()
        .user_agent(DESKTOP_USER_AGENT)
        .initialization_script(WEB_NAV_INIT_SCRIPT)
        .on_new_window(move |url, _features| {
            // 仅接管 http/https 新窗口请求并在当前摸鱼窗内导航，防止小红书/微信读书新页链接失效
            if matches!(url.scheme(), "http" | "https") {
                if let Some(win) = app_handle.get_webview_window(label) {
                    let _ = win.navigate(url);
                }
            }
            NewWindowResponse::Deny
        })
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// 主窗震动（自定义状态特效）：在 origin 附近水平正弦衰减抖动，结束后精确复位。
/// duration_ms 总时长、amplitude 初始幅度（物理像素），数值由调用方决定。
/// 跑在阻塞线程上循环 set_position（窗口方法线程安全，内部派发回主线程执行）。
pub fn shake_main(
    win: &tauri::WebviewWindow,
    origin: PhysicalPosition<i32>,
    duration_ms: u64,
    amplitude: f64,
) {
    const STEP_MS: u64 = 16;
    let mut elapsed: u64 = 0;
    while elapsed < duration_ms {
        let t = elapsed as f64 / duration_ms as f64;
        // 线性衰减包络 × 约 8Hz 正弦（周期约 125ms）
        let offset = amplitude * (1.0 - t) * (elapsed as f64 / 20.0).sin();
        let _ = win.set_position(PhysicalPosition::new(
            origin.x + offset.round() as i32,
            origin.y,
        ));
        std::thread::sleep(std::time::Duration::from_millis(STEP_MS));
        elapsed += STEP_MS;
    }
    let _ = win.set_position(origin);
}

/// 迷你窗位置持久化（带节流，Moved 事件高频触发）
pub fn save_mini_position(app: &AppHandle, pos: PhysicalPosition<i32>) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST_SAVE_MS: AtomicU64 = AtomicU64::new(0);

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let last = LAST_SAVE_MS.load(Ordering::Relaxed);
    if now.saturating_sub(last) < 800 {
        return;
    }
    LAST_SAVE_MS.store(now, Ordering::Relaxed);

    let st = app.state::<AppState>();
    let mut cfg = st.config.write().unwrap();
    cfg.settings.mini.x = Some(pos.x as f64);
    cfg.settings.mini.y = Some(pos.y as f64);
    let _ = crate::model::save(&st.config_path, &cfg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_entries_登记了微信读书和小红书() {
        let weread = find_web_entry("weread").expect("应登记 weread");
        assert_eq!(weread.label, "web-weread");
        assert_eq!(weread.title, "微信读书");
        assert_eq!(weread.url, "https://weread.qq.com/");

        let xhs = find_web_entry("xhs").expect("应登记 xhs");
        assert_eq!(xhs.label, "web-xhs");
        assert_eq!(xhs.title, "小红书");
        assert_eq!(xhs.url, "https://www.xiaohongshu.com/");
    }

    #[test]
    fn web_entries_的_url_全部可解析() {
        for e in WEB_ENTRIES {
            e.url
                .parse::<tauri::Url>()
                .unwrap_or_else(|err| panic!("WEB_ENTRIES 里 {} 的 URL 无法解析：{err}", e.id));
        }
    }

    #[test]
    fn web_entries_白名单外的_id_返回错误() {
        let err = find_web_entry("任意站点").unwrap_err();
        assert!(err.contains("未登记的网页入口"));
    }
}
