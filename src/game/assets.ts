/**
 * 素材管线：
 * - 内置 5 套 16-bit 主题资产（A 军武夜战 / B 新东京赛博 / C 红月哥特 / D 重工机甲 / E 怀旧动漫），
 *   每套含站立/6 帧双腿交叉奔跑/跳跃主角、独立枪械、大月亮、双云、夜空、专属双层城市楼群与屋顶建筑；
 * - 紫色赛博大楼仅归属 B 组，A/C/D/E 各自使用风格一致的专属双层城市楼群，切换夜景零残留；
 * - 支持应用数据目录 game/ 自定义 BGM、背景与主角图自动像素化覆盖。
 */

import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { THEME_IDS, type ThemeId } from "./themes";
import { VIEW_H, VIEW_W } from "./types";

export const HERO_STATES = ["idle", "run", "jump", "shoot", "hurt"] as const;
export type HeroState = (typeof HERO_STATES)[number];

export interface GameAssetPaths {
  bgm: string | null;
  bg: string | null;
  hero: Partial<Record<HeroState, string | null>>;
}

export interface SpriteSheet {
  img: CanvasImageSource;
  frameW: number;
  frameH: number;
  frames: number;
}

export interface ThemeAssetPack {
  hero: HTMLImageElement;
  heroRun: SpriteSheet;
  heroJump: HTMLImageElement;
  gun: HTMLImageElement;
  moon: HTMLImageElement;
  clouds: [HTMLImageElement, HTMLImageElement];
  sky: HTMLImageElement;
  roof: HTMLImageElement;
  /** 该主题专属远景 / 近景城市楼群（与 sky 主题同步切换） */
  cityFar: CanvasImageSource;
  cityNear: CanvasImageSource;
}

export interface GameSprites {
  themes: Record<ThemeId, ThemeAssetPack>;
  enemies: {
    turret: SpriteSheet;
    drone: SpriteSheet;
    dropper: HTMLCanvasElement;
    rusher: HTMLCanvasElement;
  };
  vfx: {
    shot: SpriteSheet;
    shotHit: SpriteSheet;
    explosion: SpriteSheet;
  };
  customBg: HTMLCanvasElement | null;
  heroCustom: Partial<Record<HeroState, HTMLCanvasElement>>;
  bgmPath: string | null;
}

const themeUrls = import.meta.glob("../assets/game/themes/*/*.png", {
  eager: true,
  query: "?url",
  import: "default",
}) as Record<string, string>;

const wcUrls = import.meta.glob("../assets/game/warped-city/**/*.png", {
  eager: true,
  query: "?url",
  import: "default",
}) as Record<string, string>;

function loadImage(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error(`素材加载失败：${url}`));
    img.src = url;
  });
}

function loadThemeImg(id: ThemeId, file: string): Promise<HTMLImageElement> {
  const url = themeUrls[`../assets/game/themes/${id}/${file}`];
  if (!url) return Promise.reject(new Error(`缺少主题素材：${id}/${file}`));
  return loadImage(url);
}

function loadWc(rel: string): Promise<HTMLImageElement> {
  const url = wcUrls[`../assets/game/warped-city/${rel}`];
  if (!url) return Promise.reject(new Error(`缺少内置素材：${rel}`));
  return loadImage(url);
}

function resizePixel(img: HTMLImageElement, w: number, h: number): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const ctx = c.getContext("2d")!;
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(img, 0, 0, w, h);
  return c;
}

function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * 为非赛博主题（A 军武 / C 哥特 / D 机甲 / E 怀旧）生成无缝水平平铺的 16-bit 城市楼群图层，
 * 彻底消除跨主题切换时残留的紫色赛博建筑。
 */
function buildThemeCityLayer(
  theme: Exclude<ThemeId, "b">,
  near: boolean,
): HTMLCanvasElement {
  const w = 512;
  const h = near ? 168 : 132;
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const ctx = c.getContext("2d")!;
  ctx.imageSmoothingEnabled = false;

  const palette: Record<
    Exclude<ThemeId, "b">,
    { body: string; edge: string; win: string; accent: string; seed: number }
  > = {
    a: {
      body: near ? "#142230" : "#0e1a26",
      edge: near ? "#21364a" : "#182838",
      win: near ? "#e6b450" : "#9c7c3c",
      accent: "#ef4444",
      seed: 1011,
    },
    c: {
      body: near ? "#21121c" : "#170b14",
      edge: near ? "#381e2c" : "#261420",
      win: near ? "#f59e0b" : "#b45309",
      accent: "#dc2626",
      seed: 2027,
    },
    d: {
      body: near ? "#16262e" : "#101e26",
      edge: near ? "#283e4a" : "#1d303a",
      win: near ? "#fb923c" : "#c25e1a",
      accent: "#ef4444",
      seed: 3037,
    },
    e: {
      body: near ? "#283558" : "#202b4a",
      edge: near ? "#3c4e7c" : "#304068",
      win: near ? "#fde68a" : "#d8bc78",
      accent: "#f472b6",
      seed: 4049,
    },
  };

  const pal = palette[theme];
  const rng = mulberry32(pal.seed + (near ? 99 : 0));

  let x = 0;
  while (x < w - 18) {
    const bw = Math.min(w - x, (near ? 34 : 24) + ((rng() * (near ? 36 : 26)) | 0));
    const bh = (near ? 64 : 44) + ((rng() * (near ? 82 : 66)) | 0);
    const top = h - bh;

    // 楼体轮廓 + 左侧高光边
    ctx.fillStyle = pal.body;
    ctx.fillRect(x, top, bw, bh);
    ctx.fillStyle = pal.edge;
    ctx.fillRect(x, top, 2, bh);
    ctx.fillRect(x, top, bw, 2);

    // 按主题绘制特色楼顶建筑结构
    if (theme === "a") {
      // 军武：平顶水箱 / 雷达天线 + 红灯
      if (rng() < 0.45 && bw >= 30) {
        ctx.fillStyle = pal.body;
        ctx.fillRect(x + 6, top - 10, 12, 10);
        ctx.fillStyle = pal.edge;
        ctx.fillRect(x + 6, top - 10, 12, 2);
      }
      if (rng() < 0.35) {
        const ax = x + ((bw * 0.65) | 0);
        ctx.fillStyle = pal.edge;
        ctx.fillRect(ax, top - 16, 2, 16);
        ctx.fillStyle = pal.accent;
        ctx.fillRect(ax, top - 18, 2, 2);
      }
    } else if (theme === "c") {
      // 哥特：尖顶塔楼、山墙与十字尖锥
      const cx = x + (bw >> 1);
      ctx.fillStyle = pal.body;
      const spireH = 16 + ((rng() * 18) | 0);
      for (let i = 0; i < spireH; i++) {
        const half = Math.max(1, Math.round(((spireH - i) / spireH) * (bw * 0.38)));
        ctx.fillRect(cx - half, top - i, half * 2, 1);
      }
      ctx.fillStyle = pal.edge;
      ctx.fillRect(cx, top - spireH - 4, 1, 5);
      // 城垛锯齿
      for (let mx = x; mx < x + bw - 3; mx += 6) {
        ctx.fillStyle = pal.body;
        ctx.fillRect(mx, top - 3, 3, 3);
      }
    } else if (theme === "d") {
      // 重工：烟囱、管道塔与龙门吊
      if (rng() < 0.5) {
        const sx = x + 6;
        ctx.fillStyle = pal.body;
        ctx.fillRect(sx, top - 22, 6, 22);
        ctx.fillStyle = pal.edge;
        ctx.fillRect(sx, top - 16, 6, 2);
        ctx.fillRect(sx, top - 8, 6, 2);
        ctx.fillStyle = pal.accent;
        ctx.fillRect(sx + 2, top - 24, 2, 2);
      }
      if (rng() < 0.4 && bw >= 36) {
        // 钢桁架横臂
        ctx.fillStyle = pal.edge;
        ctx.fillRect(x + bw - 14, top - 18, 2, 18);
        ctx.fillRect(x + bw - 26, top - 18, 24, 2);
      }
    } else if (theme === "e") {
      // 怀旧日式公寓：天台护栏、水箱与小天线
      ctx.fillStyle = pal.edge;
      ctx.fillRect(x + 2, top - 4, bw - 4, 1);
      for (let rx = x + 2; rx < x + bw - 2; rx += 5) {
        ctx.fillRect(rx, top - 4, 1, 4);
      }
      if (rng() < 0.4 && bw >= 28) {
        ctx.fillStyle = pal.body;
        ctx.fillRect(x + 5, top - 10, 10, 10);
      }
    }

    // 窗户点阵（哥特用竖拱窗，重工用长条厂窗，其余用精致格窗）
    const stepX = theme === "d" ? 11 : 7;
    const stepY = theme === "c" ? 11 : 8;
    const winW = theme === "d" ? 7 : 3;
    const winH = theme === "c" ? 6 : 4;
    const litRate = near ? 0.32 : 0.18;

    for (let wy = top + 7; wy < h - 8; wy += stepY) {
      for (let wx = x + 5; wx < x + bw - winW - 3; wx += stepX) {
        if (rng() < litRate) {
          ctx.fillStyle = pal.win;
          ctx.globalAlpha = near ? 0.85 : 0.65;
          ctx.fillRect(wx, wy, winW, winH);
          ctx.globalAlpha = 1;
        }
      }
    }

    x += bw + 3 + ((rng() * 10) | 0);
  }

  return c;
}

function pixelateUserImage(
  img: HTMLImageElement,
  targetW: number,
  targetH: number,
  mode: "contain" | "cover",
  darkenForNight = false,
): HTMLCanvasElement {
  const sampleW = mode === "cover" ? Math.round(targetW / 2) : targetW;
  const sampleH = mode === "cover" ? Math.round(targetH / 2) : targetH;

  const small = document.createElement("canvas");
  small.width = sampleW;
  small.height = sampleH;
  const sctx = small.getContext("2d")!;
  sctx.imageSmoothingEnabled = false;

  const iw = img.naturalWidth || 1;
  const ih = img.naturalHeight || 1;

  if (mode === "contain") {
    const scale = Math.min(sampleW / iw, sampleH / ih);
    const dw = Math.max(1, Math.round(iw * scale));
    const dh = Math.max(1, Math.round(ih * scale));
    const dx = Math.round((sampleW - dw) / 2);
    const dy = sampleH - dh;
    sctx.drawImage(img, dx, dy, dw, dh);
  } else {
    const scale = Math.max(sampleW / iw, sampleH / ih);
    const dw = Math.round(iw * scale);
    const dh = Math.round(ih * scale);
    const dx = Math.round((sampleW - dw) / 2);
    const dy = Math.round((sampleH - dh) / 2);
    sctx.drawImage(img, dx, dy, dw, dh);
  }

  const imgData = sctx.getImageData(0, 0, sampleW, sampleH);
  const d = imgData.data;
  for (let i = 0; i < d.length; i += 4) {
    if (d[i + 3] < 48) {
      d[i + 3] = 0;
      continue;
    }
    let r = d[i];
    let g = d[i + 1];
    let b = d[i + 2];
    if (darkenForNight) {
      r = Math.round(r * 0.45);
      g = Math.round(g * 0.48);
      b = Math.min(255, Math.round(b * 0.65 + 14));
    }
    d[i] = Math.round(r / 16) * 16;
    d[i + 1] = Math.round(g / 16) * 16;
    d[i + 2] = Math.round(b / 16) * 16;
    d[i + 3] = 255;
  }
  sctx.putImageData(imgData, 0, 0);

  if (sampleW === targetW && sampleH === targetH) return small;
  const out = document.createElement("canvas");
  out.width = targetW;
  out.height = targetH;
  const octx = out.getContext("2d")!;
  octx.imageSmoothingEnabled = false;
  octx.drawImage(small, 0, 0, targetW, targetH);
  return out;
}

function loadUserImage(path: string): Promise<HTMLImageElement | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => resolve(null);
    img.src = convertFileSrc(path);
  });
}

function sheet(img: HTMLImageElement, frames: number): SpriteSheet {
  return {
    img,
    frameW: Math.round(img.naturalWidth / frames),
    frameH: img.naturalHeight,
    frames,
  };
}

async function loadThemePack(
  id: ThemeId,
  cyberFar: HTMLImageElement,
  cyberNear: HTMLImageElement,
): Promise<ThemeAssetPack> {
  const [hero, heroRunImg, heroJump, gun, moon, cloud1, cloud2, sky, roof] = await Promise.all([
    loadThemeImg(id, "hero.png"),
    loadThemeImg(id, "hero-run.png"),
    loadThemeImg(id, "hero-jump.png"),
    loadThemeImg(id, "gun.png"),
    loadThemeImg(id, "moon.png"),
    loadThemeImg(id, "cloud-1.png"),
    loadThemeImg(id, "cloud-2.png"),
    loadThemeImg(id, "sky.png"),
    loadThemeImg(id, "roof.png"),
  ]);

  const cityFar = id === "b" ? cyberFar : buildThemeCityLayer(id, false);
  const cityNear = id === "b" ? cyberNear : buildThemeCityLayer(id, true);

  return {
    hero,
    heroRun: sheet(heroRunImg, 6),
    heroJump,
    gun,
    moon,
    clouds: [cloud1, cloud2],
    sky,
    roof,
    cityFar,
    cityNear,
  };
}

export async function loadGameAssets(): Promise<GameSprites> {
  const [
    cyberFar,
    cyberNear,
    eDrone,
    eTurret,
    ePolice,
    eRed,
    vShot,
    vShotHit,
    vExplosion,
  ] = await Promise.all([
    loadWc("bg/buildings-bg.png"),
    loadWc("bg/near-buildings-bg.png"),
    loadWc("enemies/drone.png"),
    loadWc("enemies/turret.png"),
    loadWc("enemies/v-police.png"),
    loadWc("enemies/v-red.png"),
    loadWc("vfx/shot.png"),
    loadWc("vfx/shot-hit.png"),
    loadWc("vfx/explosion.png"),
  ]);

  const themeEntries = await Promise.all(
    THEME_IDS.map(async (id) => [id, await loadThemePack(id, cyberFar, cyberNear)] as const),
  );
  const themes = Object.fromEntries(themeEntries) as Record<ThemeId, ThemeAssetPack>;

  let paths: GameAssetPaths = { bgm: null, bg: null, hero: {} };
  try {
    paths = await invoke<GameAssetPaths>("get_game_assets");
  } catch {
    paths = { bgm: null, bg: null, hero: {} };
  }

  const heroCustom: Partial<Record<HeroState, HTMLCanvasElement>> = {};
  await Promise.all(
    HERO_STATES.map(async (state) => {
      const p = paths.hero?.[state];
      if (!p) return;
      const userImg = await loadUserImage(p);
      if (userImg) {
        heroCustom[state] = pixelateUserImage(userImg, 56, 56, "contain", false);
      }
    }),
  );

  let customBg: HTMLCanvasElement | null = null;
  if (paths.bg) {
    const bgImg = await loadUserImage(paths.bg);
    if (bgImg) {
      customBg = pixelateUserImage(bgImg, VIEW_W, VIEW_H, "cover", true);
    }
  }

  return {
    themes,
    enemies: {
      turret: sheet(eTurret, 6),
      drone: sheet(eDrone, 5),
      dropper: resizePixel(eRed, 40, 26),
      rusher: resizePixel(ePolice, 64, 24),
    },
    vfx: {
      shot: sheet(vShot, 3),
      shotHit: sheet(vShotHit, 4),
      explosion: sheet(vExplosion, 6),
    },
    customBg,
    heroCustom,
    bgmPath: paths.bgm ?? null,
  };
}
