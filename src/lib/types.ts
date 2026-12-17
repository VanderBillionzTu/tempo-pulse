// 与 src-tauri/src/model.rs 一一对应（serde camelCase）
// 若修改任一侧，需同步另一侧

export type StateKind = "focus" | "rest" | "slack" | "custom";

/** 进入自定义状态块时播放的特效类型；新增类型只改这里和 effects.ts 的播放器注册表 */
export type StateEffectType = "shake" | "finale";

export interface PulseState {
  id: string;
  label: string;
  emoji: string | null;
  color: string;
  kind: StateKind;
  /** 特效总开关（「单独开关」的载体）：关掉时保留所选组合但到点不播。仅对 custom 类型生效 */
  effectsEnabled?: boolean;
  /** 进入该状态块时播放的特效；空数组 = 没选特效。仅对 custom 类型生效 */
  effects?: StateEffectType[];
}

export interface TimeBlock {
  id: string;
  /** "HH:MM"，墙钟时间 */
  start: string;
  /** "HH:MM"，必须大于 start */
  end: string;
  stateId: string;
  note: string | null;
}

export interface Schedule {
  id: string;
  name: string;
  blocks: TimeBlock[];
  /** 生效日，1=周一 … 7=周日 */
  activeDays: number[];
}

export interface MiniSettings {
  x: number | null;
  y: number | null;
  visible: boolean;
  /** 跨桌面常驻：切换 Space / 全屏应用时仍然可见（与 Rust 侧同步） */
  alwaysVisible: boolean;
}

export type RestBgType = "color" | "gradient" | "image";
export type RestStrictness = "skippable" | "locked";
export type RestMode = "fullscreen" | "window";

export interface RestScreenSettings {
  mode: RestMode;
  bgType: RestBgType;
  /** color: "#RRGGBB" / gradient: CSS gradient 字符串 / image: 资产路径 */
  bgValue: string;
  title: string;
  strictness: RestStrictness;
}

/** 法定工作日设置；自动数据来自 holiday-cn，holidays/workdays 仅作手动补充 */
export interface LegalDaysSettings {
  enabled: boolean;
  /** 手动补充的放假日（"YYYY-MM-DD"，可选） */
  holidays: string[];
  /** 手动补充的补班日（可选） */
  workdays: string[];
  /** 自动更新节假日数据（holiday-cn） */
  autoUpdate: boolean;
  lastUpdated: string | null;
}

export type ThemeName = "dark" | "light";
export type TimerMode = "schedule" | "pomodoro";
export type PomodoroPhase = "focus" | "shortBreak" | "longBreak";

export interface PomodoroSettings {
  focusMins: number;
  shortBreakMins: number;
  longBreakMins: number;
  longBreakInterval: number;
  focusStateId: string | null;
  shortBreakStateId: string | null;
  longBreakStateId: string | null;
  autoAdvance: boolean;
}

export interface PomodoroSnapshot {
  phase: PomodoroPhase;
  round: number;
  totalRounds: number;
  paused: boolean;
  waitingNext: boolean;
  completedToday: number;
  note: string | null;
}

export interface Settings {
  mini: MiniSettings;
  restScreen: RestScreenSettings;
  legalDays: LegalDaysSettings;
  /** 当前计时模式：时间表或番茄钟（平级） */
  mode: TimerMode;
  /** 番茄钟可配置参数 */
  pomodoro: PomodoroSettings;
  /** 节奏总开关；停止时不计时、不提醒（与 Rust 侧同步） */
  running: boolean;
  /** 是否完成过新手引导 */
  onboarded: boolean;
  /** 界面主题：gruvbox 双主题 */
  theme: ThemeName;
  /** 块结束预告：专注提前 5 分钟 / 摸鱼提前 2 分钟 */
  endReminders: boolean;
  autostart: boolean;
  notifications: boolean;
}

export interface AppConfig {
  states: PulseState[];
  schedules: Schedule[];
  settings: Settings;
}

/** 引擎每秒推送的快照，也是 transition 事件的载荷 */
export interface PulseSnapshot {
  /** 当前状态（被跳过或空隙期为 null） */
  state: PulseState | null;
  blockNote: string | null;
  blockId: string | null;
  remainingSecs: number;
  /** 当前块已进行比例 0~1 */
  progress: number;
  /** 下一个切换点 "HH:MM" */
  nextAt: string | null;
  nextStateLabel: string | null;
  /** 当前生效的时间表名 */
  scheduleName: string | null;
  /** "HH:MM:SS" 引擎时钟 */
  now: string;
  isIdle: boolean;
  /** 总开关；false 时其余字段清零（已停止） */
  running: boolean;
  /** 当前生效计时模式 */
  mode: TimerMode;
  /** 番茄钟附加快照信息（schedule 模式为 null） */
  pomodoro: PomodoroSnapshot | null;
}

export interface TransitionPayload {
  from: PulseState | null;
  to: PulseSnapshot;
  /** 切换是否时间推进造成（引擎已观察过至少一个 tick）。应用启动首帧、
   *  停止后重开的第一帧为 false：用户不是时间到了才进入该块，不播特效 */
  timeDriven?: boolean;
}
