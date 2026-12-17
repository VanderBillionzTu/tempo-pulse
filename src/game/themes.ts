/** 游戏 5 套 16-bit 资产主题元数据与 6 部位自由混搭持久化配置。 */

export const THEME_IDS = ["a", "b", "c", "d", "e"] as const;
export type ThemeId = (typeof THEME_IDS)[number];

export const ASSET_SLOTS = ["hero", "gun", "moon", "clouds", "sky", "roof"] as const;
export type AssetSlot = (typeof ASSET_SLOTS)[number];

export type GameAppearance = Record<AssetSlot, ThemeId>;

export interface ThemeMeta {
  id: ThemeId;
  name: string;
  shortName: string;
  desc: string;
  skyTop: string;
  wallFill: string;
  winColor: string;
  moonGlow: string;
  muzzleColor: string;
  /** roof.png 图像中真正供主角踩踏的屋顶顶面像素行（上方为水塔/护栏/招牌） */
  roofSurfaceY: number;
}

export const THEME_METAS: Record<ThemeId, ThemeMeta> = {
  a: {
    id: "a",
    name: "A · 军武夜战",
    shortName: "军武",
    desc: "魂斗罗红头带特种兵、脉冲机枪、探照灯夜空与水泥水塔屋顶",
    skyTop: "#0e1e2d",
    wallFill: "#20272d",
    winColor: "#e6b450",
    moonGlow: "#cbd5e1",
    muzzleColor: "#fbbf24",
    roofSurfaceY: 32,
  },
  b: {
    id: "b",
    name: "B · 新东京赛博",
    shortName: "赛博",
    desc: "发光护目镜特工、青蓝光轨步枪、洋红星夜与全息霓虹屋顶",
    skyTop: "#141939",
    wallFill: "#1b2136",
    winColor: "#38bdf8",
    moonGlow: "#a5b4fc",
    muzzleColor: "#38bdf8",
    roofSurfaceY: 14,
  },
  c: {
    id: "c",
    name: "C · 红月哥特",
    shortName: "哥特",
    desc: "风衣红围巾猎人、双管连发步枪、绯红血月与铁艺石砌屋顶",
    skyTop: "#1a0d1e",
    wallFill: "#261f23",
    winColor: "#f59e0b",
    moonGlow: "#f87171",
    muzzleColor: "#fb923c",
    roofSurfaceY: 11,
  },
  d: {
    id: "d",
    name: "D · 重工机甲",
    shortName: "机甲",
    desc: "绿面罩重装动力甲、六管加特林、琥珀金月与重钢工厂屋顶",
    skyTop: "#132533",
    wallFill: "#2a2d30",
    winColor: "#fb923c",
    moonGlow: "#fcd34d",
    muzzleColor: "#facc15",
    roofSurfaceY: 5,
  },
  e: {
    id: "e",
    name: "E · 怀旧动漫",
    shortName: "怀旧",
    desc: "棒球夹克少年、白橙科幻冲锋枪、奶油满月与日式公寓天台",
    skyTop: "#2f5387",
    wallFill: "#3e4257",
    winColor: "#fde68a",
    moonGlow: "#fef08a",
    muzzleColor: "#fb923c",
    roofSurfaceY: 20,
  },
};

export const THEME_LIST: ThemeMeta[] = THEME_IDS.map((id) => THEME_METAS[id]);

export const SLOT_LABELS: Record<AssetSlot, string> = {
  hero: "主角人物",
  gun: "武器枪械",
  moon: "大月亮",
  clouds: "像素云层",
  sky: "远景夜空",
  roof: "屋顶建筑",
};

export const DEFAULT_APPEARANCE: GameAppearance = {
  hero: "a",
  gun: "a",
  moon: "a",
  clouds: "a",
  sky: "a",
  roof: "a",
};

const APPEARANCE_KEY = "tempo-pulse.game.appearance.v1";

function isThemeId(v: unknown): v is ThemeId {
  return typeof v === "string" && (THEME_IDS as readonly string[]).includes(v);
}

export function makeFullPreset(id: ThemeId): GameAppearance {
  return { hero: id, gun: id, moon: id, clouds: id, sky: id, roof: id };
}

export function loadAppearance(): GameAppearance {
  try {
    const raw = localStorage.getItem(APPEARANCE_KEY);
    if (!raw) return { ...DEFAULT_APPEARANCE };
    const parsed = JSON.parse(raw) as Record<string, unknown>;
    const out: GameAppearance = { ...DEFAULT_APPEARANCE };
    for (const slot of ASSET_SLOTS) {
      if (isThemeId(parsed[slot])) out[slot] = parsed[slot];
    }
    return out;
  } catch {
    return { ...DEFAULT_APPEARANCE };
  }
}

export function saveAppearance(appearance: GameAppearance): void {
  try {
    localStorage.setItem(APPEARANCE_KEY, JSON.stringify(appearance));
  } catch {
    /* 忽略本地存储写入异常 */
  }
}
