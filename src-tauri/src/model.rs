//! 领域模型与持久化。
//! 与前端 src/lib/types.ts 一一对应（serde camelCase），修改任一侧需同步另一侧。

use chrono::{Datelike, Local, NaiveDate};
use serde::{ser::SerializeStruct, Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum StateKind {
    Focus,
    Rest,
    Slack,
    Custom,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PulseState {
    pub id: String,
    pub label: String,
    pub emoji: Option<String>,
    pub color: String,
    pub kind: StateKind,
    /// 特效总开关（「单独开关」的载体）：关掉时保留所选组合但到点不播。仅对 custom 类型生效
    #[serde(default = "default_true")]
    pub effects_enabled: bool,
    /// 进入该状态块时播放的特效；空数组 = 没选特效。仅对 custom 类型生效
    #[serde(default)]
    pub effects: Vec<String>,
}

/// 序列化键名固定 camelCase（与前端 types.ts 对应）。特效两个字段只对 custom 有意义：
/// 其他类型不写这两个键，config.json 与前端收到的数据保持干净
/// （存量配置里 focus/slack/rest 已写入的这两个字段，下一次保存时随之消失）。
impl Serialize for PulseState {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let custom = self.kind == StateKind::Custom;
        let mut s = serializer.serialize_struct("PulseState", if custom { 7 } else { 5 })?;
        s.serialize_field("id", &self.id)?;
        s.serialize_field("label", &self.label)?;
        s.serialize_field("emoji", &self.emoji)?;
        s.serialize_field("color", &self.color)?;
        s.serialize_field("kind", &self.kind)?;
        if custom {
            s.serialize_field("effectsEnabled", &self.effects_enabled)?;
            s.serialize_field("effects", &self.effects)?;
        }
        s.end()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeBlock {
    pub id: String,
    /// "HH:MM" 墙钟时间
    pub start: String,
    /// "HH:MM"，必须大于 start（不支持跨午夜）
    pub end: String,
    pub state_id: String,
    pub note: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: String,
    pub name: String,
    pub blocks: Vec<TimeBlock>,
    /// 生效日，1=周一 … 7=周日（v1.0.0 之前的时间表没有这个键，解析时补空）
    #[serde(default)]
    pub active_days: Vec<u8>,
}

fn default_true() -> bool {
    true
}

fn default_theme() -> String {
    "dark".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MiniSettings {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub visible: bool,
    /// 跨桌面常驻：切换 Space / 全屏应用时迷你窗仍然可见
    #[serde(default = "default_true")]
    pub always_visible: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestScreenSettings {
    /// "fullscreen" | "window"
    #[serde(default = "default_rest_mode")]
    pub mode: String,
    /// "color" | "gradient" | "image"
    pub bg_type: String,
    /// color: "#RRGGBB" / gradient: CSS gradient / image: 资产绝对路径
    pub bg_value: String,
    pub title: String,
    /// "skippable" | "postpone-once" | "locked"
    pub strictness: String,
}

fn default_rest_mode() -> String {
    "fullscreen".into()
}

/// 法定工作日设置。
/// 自动数据来自 holiday-cn（内置离线 + 可自动更新，见 holidays.rs）；
/// `holidays` / `workdays` 仅作为用户「手动补充」，通常留空。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LegalDaysSettings {
    pub enabled: bool,
    pub holidays: Vec<String>,
    pub workdays: Vec<String>,
    /// 自动更新节假日数据（holiday-cn）
    #[serde(default = "default_true")]
    pub auto_update: bool,
    #[serde(default)]
    pub last_updated: Option<String>,
}

/// v1.0.x 内置的旧默认数据：仅用于把「未修改过」的存量配置迁移为跟随自动数据
pub const LEGACY_HOLIDAYS: [&str; 33] = [
    "2026-01-01", "2026-01-02", "2026-01-03", //
    "2026-02-15", "2026-02-16", "2026-02-17", "2026-02-18", "2026-02-19",
    "2026-02-20", "2026-02-21", "2026-02-22", "2026-02-23", //
    "2026-04-04", "2026-04-05", "2026-04-06", //
    "2026-05-01", "2026-05-02", "2026-05-03", "2026-05-04", "2026-05-05", //
    "2026-06-19", "2026-06-20", "2026-06-21", //
    "2026-09-25", "2026-09-26", "2026-09-27", //
    "2026-10-01", "2026-10-02", "2026-10-03", "2026-10-04", "2026-10-05",
    "2026-10-06", "2026-10-07",
];
pub const LEGACY_WORKDAYS: [&str; 6] = [
    "2026-01-04", "2026-02-14", "2026-02-28", "2026-05-09", "2026-09-20",
    "2026-10-10",
];

fn default_legal_days() -> LegalDaysSettings {
    LegalDaysSettings {
        enabled: true,
        holidays: vec![],
        workdays: vec![],
        auto_update: true,
        last_updated: None,
    }
}

/// 迁移 v1.0.x 的硬编码默认数据：内容与旧默认一致视为「未修改」→ 清空以跟随自动数据；
/// 用户改过 → 保留为手动补充。返回是否发生了迁移。
pub fn migrate_legacy_legal_days(cfg: &mut AppConfig) -> bool {
    let legal = &mut cfg.settings.legal_days;
    let legacy_holidays: Vec<String> = LEGACY_HOLIDAYS.iter().map(|s| s.to_string()).collect();
    let legacy_workdays: Vec<String> = LEGACY_WORKDAYS.iter().map(|s| s.to_string()).collect();
    let same = legal.holidays == legacy_holidays && legal.workdays == legacy_workdays;
    // 排序后比较，容忍用户端可能的顺序差异
    let same_sorted = {
        let mut h1 = legal.holidays.clone();
        let mut h2 = legacy_holidays.clone();
        h1.sort();
        h2.sort();
        let mut w1 = legal.workdays.clone();
        let mut w2 = legacy_workdays.clone();
        w1.sort();
        w2.sort();
        h1 == h2 && w1 == w2
    };
    if same || same_sorted {
        legal.holidays = vec![];
        legal.workdays = vec![];
        true
    } else {
        false
    }
}

/// 计时模式：时间表（按墙钟时间块自动推进）与番茄钟（相对倒计时循环）完全平级
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum TimerMode {
    #[default]
    Schedule,
    Pomodoro,
}

fn default_focus_mins() -> u32 {
    25
}
fn default_short_break_mins() -> u32 {
    5
}
fn default_long_break_mins() -> u32 {
    15
}
fn default_long_break_interval() -> u32 {
    4
}

/// 番茄钟可配置参数：各阶段时长、长休轮数、绑定的状态与是否自动进入下一段
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PomodoroSettings {
    #[serde(default = "default_focus_mins")]
    pub focus_mins: u32,
    #[serde(default = "default_short_break_mins")]
    pub short_break_mins: u32,
    #[serde(default = "default_long_break_mins")]
    pub long_break_mins: u32,
    #[serde(default = "default_long_break_interval")]
    pub long_break_interval: u32,
    /// 专注阶段绑定的状态 id（空则自动匹配第一个 focus 状态）
    #[serde(default)]
    pub focus_state_id: Option<String>,
    /// 短休阶段绑定的状态 id（空则自动匹配第一个 rest 状态）
    #[serde(default)]
    pub short_break_state_id: Option<String>,
    /// 长休阶段绑定的状态 id（空则自动匹配第一个 rest 状态）
    #[serde(default)]
    pub long_break_state_id: Option<String>,
    /// 阶段归零后是否自动开始下一阶段；false 时提醒并停在等待手动开始
    #[serde(default = "default_true")]
    pub auto_advance: bool,
}

impl Default for PomodoroSettings {
    fn default() -> Self {
        Self {
            focus_mins: default_focus_mins(),
            short_break_mins: default_short_break_mins(),
            long_break_mins: default_long_break_mins(),
            long_break_interval: default_long_break_interval(),
            focus_state_id: None,
            short_break_state_id: None,
            long_break_state_id: None,
            auto_advance: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub mini: MiniSettings,
    pub rest_screen: RestScreenSettings,
    #[serde(default = "default_legal_days")]
    pub legal_days: LegalDaysSettings,
    /// 当前生效的计时模式（老配置缺此字段默认 schedule）
    #[serde(default)]
    pub mode: TimerMode,
    /// 番茄钟模式配置（老配置缺此字段自动补 25/5/15/4 默认档）
    #[serde(default)]
    pub pomodoro: PomodoroSettings,
    /// 是否在跑节奏；停止后引擎不计时、不弹休息屏、不发通知
    /// （老配置缺此字段时默认 true，升级用户行为不变）
    #[serde(default = "default_true")]
    pub running: bool,
    /// 是否完成过新手引导（老配置默认 true，避免升级后弹引导）
    #[serde(default = "default_true")]
    pub onboarded: bool,
    /// 界面主题："dark" | "light"（gruvbox）
    #[serde(default = "default_theme")]
    pub theme: String,
    /// 块结束预告提醒：专注类提前 5 分钟、摸鱼类提前 2 分钟各通知一次
    #[serde(default = "default_true")]
    pub end_reminders: bool,
    pub autostart: bool,
    pub notifications: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub states: Vec<PulseState>,
    pub schedules: Vec<Schedule>,
    pub settings: Settings,
}

impl Default for AppConfig {
    fn default() -> Self {
        let focus = PulseState {
            id: uuid::Uuid::new_v4().to_string(),
            label: "认真工作".into(),
            emoji: Some("💪".into()),
            color: "#d65d0e".into(), // gruvbox orange
            kind: StateKind::Focus,
            effects_enabled: true,
            effects: vec![],
        };
        let slack = PulseState {
            id: uuid::Uuid::new_v4().to_string(),
            label: "摸鱼".into(),
            emoji: Some("🐟".into()),
            color: "#83a598".into(), // gruvbox blue
            kind: StateKind::Slack,
            effects_enabled: true,
            effects: vec![],
        };
        let rest = PulseState {
            id: uuid::Uuid::new_v4().to_string(),
            label: "休息".into(),
            emoji: Some("☕".into()),
            color: "#689d6a".into(), // gruvbox aqua
            kind: StateKind::Rest,
            effects_enabled: true,
            effects: vec![],
        };

        AppConfig {
            states: vec![focus, slack, rest],
            // 新装不预置时间表：一进来就计时体验不好，节奏交给引导/用户自己定义
            schedules: vec![],
            settings: Settings {
                mini: MiniSettings { x: None, y: None, visible: true, always_visible: true },
                rest_screen: RestScreenSettings {
                    mode: default_rest_mode(),
                    bg_type: "gradient".into(),
                    bg_value: "linear-gradient(135deg, #282828 0%, #458588 60%, #689d6a 100%)".into(),
                    title: "该休息啦 ☕".into(),
                    strictness: "skippable".into(),
                },
                legal_days: default_legal_days(),
                mode: TimerMode::Schedule,
                pomodoro: PomodoroSettings::default(),
                // 新装默认停止 + 未引导：由新手引导完成后开始
                running: false,
                onboarded: false,
                theme: default_theme(),
                end_reminders: true,
                autostart: false,
                notifications: true,
            },
        }
    }
}

/// 读取配置；文件不存在或损坏时回退默认值并立即落盘。
/// v1.0.x 的硬编码法定日数据在此迁移为「跟随自动数据」。
/// 解析失败时先把原文件备份到同目录（`.broken-<时间戳>`）再覆盖，用户数据不无声消失。
pub fn load_or_default(path: &Path) -> AppConfig {
    match std::fs::read_to_string(path) {
        Ok(content) => match serde_json::from_str::<AppConfig>(&content) {
            Ok(mut cfg) => {
                // v1.3 移除「可延时一次」档位：老配置迁移为可跳过
                if cfg.settings.rest_screen.strictness == "postpone-once" {
                    cfg.settings.rest_screen.strictness = "skippable".into();
                    let _ = save(path, &cfg);
                }
                if migrate_legacy_legal_days(&mut cfg) {
                    println!("[tempo-pulse] 已迁移旧版法定日数据 → 跟随自动更新");
                    let _ = save(path, &cfg);
                }
                cfg
            }
            Err(e) => {
                eprintln!("[tempo-pulse] 配置解析失败，使用默认配置: {e}");
                let cfg = AppConfig::default();
                // 备份成功才允许默认配置覆盖原文件；备份失败（目录只读等）时
                // 保留原文件不动，应用带默认配置继续跑，等用户手动处理
                match backup_broken(path) {
                    Ok(backup) => {
                        eprintln!("[tempo-pulse] 原文件已备份到 {}", backup.display());
                        let _ = save(path, &cfg);
                    }
                    Err(err) => {
                        eprintln!("[tempo-pulse] 备份失败（{err}），保留原文件不覆盖");
                    }
                }
                cfg
            }
        },
        Err(_) => {
            let cfg = AppConfig::default();
            let _ = save(path, &cfg);
            cfg
        }
    }
}

/// 把解析失败的原文件复制一份到同目录 `<原名>.broken-<时间戳>`，返回备份路径。
/// 用复制而不是改名：备份完成之前原文件必须原样留在原地，覆盖只发生在随后的 save。
fn backup_broken(path: &Path) -> std::io::Result<PathBuf> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "config.json".into());
    let ts = Local::now().format("%Y%m%d-%H%M%S");
    let backup = path.with_file_name(format!("{name}.broken-{ts}"));
    std::fs::copy(path, &backup).map(|_| backup)
}

pub fn save(path: &Path, cfg: &AppConfig) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let content = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    std::fs::write(path, content).map_err(|e| e.to_string())
}

/// 周几（1=周一 … 7=周日）
pub fn weekday_index(date: NaiveDate) -> u8 {
    date.weekday().num_days_from_monday() as u8 + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_has_no_schedules_and_starts_stopped() {
        let cfg = AppConfig::default();
        assert!(cfg.schedules.is_empty());
        assert!(!cfg.settings.running);
        assert!(!cfg.settings.onboarded);
        assert_eq!(cfg.states.len(), 3); // 引导用的三个基础状态
        // 默认不再硬编码节假日，改为跟随自动数据
        assert!(cfg.settings.legal_days.holidays.is_empty());
        assert!(cfg.settings.legal_days.workdays.is_empty());
        assert!(cfg.settings.legal_days.auto_update);
        assert_eq!(cfg.settings.theme, "dark");
    }

    #[test]
    fn legacy_config_defaults_theme_to_dark() {
        // 缺 theme 字段的旧配置反序列化时默认 dark
        let json = serde_json::json!({
            "states": [],
            "schedules": [],
            "settings": {
                "mini": {"x": null, "y": null, "visible": true},
                "restScreen": {"bgType": "color", "bgValue": "#000000", "title": "t", "subtitle": "s", "strictness": "skippable"},
                "running": true,
                "autostart": false,
                "notifications": true
            }
        });
        let cfg: AppConfig = serde_json::from_value(json).unwrap();
        assert_eq!(cfg.settings.theme, "dark");
    }

    #[test]
    fn migration_clears_unmodified_legacy_data() {
        let mut cfg = AppConfig::default();
        cfg.settings.legal_days.holidays = LEGACY_HOLIDAYS.iter().map(|s| s.to_string()).collect();
        cfg.settings.legal_days.workdays = LEGACY_WORKDAYS.iter().map(|s| s.to_string()).collect();
        assert!(migrate_legacy_legal_days(&mut cfg));
        assert!(cfg.settings.legal_days.holidays.is_empty());
        assert!(cfg.settings.legal_days.workdays.is_empty());
    }

    #[test]
    fn migration_keeps_user_modified_data() {
        let mut cfg = AppConfig::default();
        cfg.settings.legal_days.holidays = vec!["2027-01-01".into()]; // 用户手改过
        assert!(!migrate_legacy_legal_days(&mut cfg));
        assert_eq!(cfg.settings.legal_days.holidays, vec!["2027-01-01".to_string()]);
    }

    #[test]
    fn legacy_config_deserializes_and_migrates() {
        // v1.0.x 的完整配置（含旧硬编码数据）应能加载并完成迁移
        let json = serde_json::json!({
            "states": [],
            "schedules": [],
            "settings": {
                "mini": {"x": null, "y": null, "visible": true},
                "restScreen": {"bgType": "color", "bgValue": "#000000", "title": "t", "subtitle": "s", "strictness": "skippable"},
                "legalDays": {"enabled": true, "holidays": Vec::from(LEGACY_HOLIDAYS), "workdays": Vec::from(LEGACY_WORKDAYS)},
                "running": true,
                "autostart": false,
                "notifications": true
            }
        });
        let mut cfg: AppConfig = serde_json::from_value(json).unwrap();
        assert!(migrate_legacy_legal_days(&mut cfg));
        assert!(cfg.settings.legal_days.holidays.is_empty());
    }

    #[test]
    fn legacy_config_keeps_running_and_skips_onboarding() {
        // 老版本配置没有 running/onboarded 字段，反序列化应默认 true
        let legacy = r##"{
            "states": [],
            "schedules": [{"id":"a","name":"n","blocks":[],"activeDays":[1]}],
            "settings": {
                "mini": {"x":null,"y":null,"visible":true},
                "restScreen": {"bgType":"color","bgValue":"#000000","title":"t","subtitle":"s","strictness":"skippable"},
                "autostart": false,
                "notifications": true
            }
        }"##;
        let cfg: AppConfig = serde_json::from_str(legacy).unwrap();
        assert!(cfg.settings.running);
        assert!(cfg.settings.onboarded);
        assert!(cfg.settings.legal_days.enabled);
        assert!(cfg.settings.mini.always_visible);
        assert_eq!(cfg.settings.rest_screen.mode, "fullscreen");
    }

    #[test]
    fn legacy_state_without_effect_fields_defaults() {
        // 第 1 期前的旧配置：状态没有 effectsEnabled / effects 字段，
        // 反序列化补默认（总开关开、特效为空），其余字段不丢
        let legacy = r##"{
            "id":"s1","label":"写作","emoji":"✍️","color":"#d3869b","kind":"custom"
        }"##;
        let s: PulseState = serde_json::from_str(legacy).unwrap();
        assert!(s.effects_enabled);
        assert!(s.effects.is_empty());
        assert_eq!(s.label, "写作");
        assert_eq!(s.kind, StateKind::Custom);
    }

    #[test]
    fn effect_fields_roundtrip_camel_case() {
        // 新字段以 camelCase 序列化（与前端 types.ts 对应）；总开关关掉时所选组合原样保留
        let s = PulseState {
            id: "s1".into(),
            label: "写作".into(),
            emoji: None,
            color: "#d3869b".into(),
            kind: StateKind::Custom,
            effects_enabled: false,
            effects: vec!["shake".into(), "finale".into()],
        };
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["effectsEnabled"], false);
        assert_eq!(v["effects"], serde_json::json!(["shake", "finale"]));
        let back: PulseState = serde_json::from_value(v).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn non_custom_state_omits_effect_fields() {
        // 特效字段只对 custom 有意义：focus/slack/rest 序列化时不写这两个键，
        // 反序列化照常补默认值，结构体字段不丢
        let s = PulseState {
            id: "st-focus".into(),
            label: "专注".into(),
            emoji: None,
            color: "#b8bb26".into(),
            kind: StateKind::Focus,
            effects_enabled: false,
            effects: vec!["shake".into()],
        };
        let v = serde_json::to_value(&s).unwrap();
        assert!(v.get("effectsEnabled").is_none());
        assert!(v.get("effects").is_none());
        let back: PulseState = serde_json::from_value(v).unwrap();
        assert_eq!(back.kind, StateKind::Focus);
        assert!(back.effects_enabled);
        assert!(back.effects.is_empty());
    }

    #[test]
    fn legacy_config_file_loads_states_with_effect_defaults() {
        // 旧格式 config.json（状态无特效字段）落临时文件走 load_or_default：
        // 正常加载，状态补上默认特效字段；临时文件用后即删，不碰真实配置
        let path = std::env::temp_dir()
            .join(format!("tempo-pulse-test-legacy-effects-{}.json", std::process::id()));
        let legacy = r##"{
            "states": [{"id":"s1","label":"写作","emoji":null,"color":"#d3869b","kind":"custom"}],
            "schedules": [],
            "settings": {
                "mini": {"x":null,"y":null,"visible":true},
                "restScreen": {"bgType":"color","bgValue":"#000000","title":"t","subtitle":"s","strictness":"skippable"},
                "autostart": false,
                "notifications": true
            }
        }"##;
        std::fs::write(&path, legacy).unwrap();
        let cfg = load_or_default(&path);
        let _ = std::fs::remove_file(&path);
        let s = &cfg.states[0];
        assert_eq!(s.kind, StateKind::Custom);
        assert!(s.effects_enabled);
        assert!(s.effects.is_empty());
    }

    #[test]
    fn broken_config_backed_up_before_default_overwrites() {
        // 解析失败：原文件先备份到同目录 .broken-<时间戳>（内容原样），
        // 原路径随后才是默认配置，用户自建的状态和时间表不无声消失
        let dir = std::env::temp_dir();
        let path = dir.join(format!("tempo-pulse-test-broken-{}.json", std::process::id()));
        let broken = r##"{"states": [这才是用户自建的状态，但不是合法 JSON"##;
        std::fs::write(&path, broken).unwrap();
        let cfg = load_or_default(&path);
        let overwritten = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(cfg.states.len(), 3); // 回退默认配置
        assert_ne!(overwritten, broken); // 原路径已被默认配置覆盖

        let prefix = format!("tempo-pulse-test-broken-{}.json.broken-", std::process::id());
        let backups: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| {
                let p = e.ok()?.path();
                p.file_name()?.to_str()?.starts_with(&prefix).then_some(p)
            })
            .collect();
        assert_eq!(backups.len(), 1, "应恰好备份一份");
        assert_eq!(std::fs::read_to_string(&backups[0]).unwrap(), broken);
        let _ = std::fs::remove_file(&backups[0]);
    }

    #[test]
    fn legacy_schedule_without_active_days_parses() {
        // v1.0.0 之前的时间表没有 activeDays 键：照常解析（生效日补空），
        // 不再因缺字段让整个 config.json 报废、被备份回退
        let json = serde_json::json!({
            "states": [],
            "schedules": [{"id": "a", "name": "老表", "blocks": []}],
            "settings": {
                "mini": {"x": null, "y": null, "visible": true},
                "restScreen": {"bgType": "color", "bgValue": "#000000", "title": "t", "subtitle": "s", "strictness": "skippable"},
                "autostart": false,
                "notifications": true
            }
        });
        let cfg: AppConfig = serde_json::from_value(json).unwrap();
        assert_eq!(cfg.schedules.len(), 1);
        assert_eq!(cfg.schedules[0].active_days, Vec::<u8>::new());
    }

    #[test]
    fn legacy_config_defaults_to_schedule_mode_and_default_pomodoro() {
        let json = serde_json::json!({
            "states": [],
            "schedules": [],
            "settings": {
                "mini": {"x": null, "y": null, "visible": true},
                "restScreen": {"bgType": "color", "bgValue": "#000000", "title": "t", "strictness": "skippable"},
                "autostart": false,
                "notifications": true
            }
        });
        let cfg: AppConfig = serde_json::from_value(json).unwrap();
        assert_eq!(cfg.settings.mode, TimerMode::Schedule);
        assert_eq!(cfg.settings.pomodoro.focus_mins, 25);
        assert_eq!(cfg.settings.pomodoro.short_break_mins, 5);
        assert_eq!(cfg.settings.pomodoro.long_break_mins, 15);
        assert_eq!(cfg.settings.pomodoro.long_break_interval, 4);
        assert!(cfg.settings.pomodoro.auto_advance);
    }
}
