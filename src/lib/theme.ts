import { settingsApi } from './settingsApi';

// Temas disponibles: original (bloqueado), custom (todo personalizable) y dark
// (negro puro; solo cambia el acento).
export type ThemeMode = 'original' | 'custom' | 'dark';

// Todos los ajustes de apariencia en un solo objeto.
export interface ThemeSettings {
  mode: ThemeMode;
  accent: string;
  shade: number;
  level: number;
  tint: number;
  surface: number;
  border: number;
  text: number;
}

const THEME_KEY = 'app.theme';
const ACCENT_KEY = 'app.accent';
const SHADE_KEY = 'app.accentShade';
const LEVEL_KEY = 'app.themeLevel';
const TINT_KEY = 'app.themeTint';
const SURFACE_KEY = 'app.themeSurface';
const BORDER_KEY = 'app.themeBorder';
const TEXT_KEY = 'app.themeText';

export const DEFAULT_THEME: ThemeMode = 'original';
export const DEFAULT_ACCENT = '#38bdf8';

// Acentuación del color: desplazamiento de luminosidad en porcentaje
// (-100 = totalmente oscuro .. +100 = totalmente claro).
export const DEFAULT_SHADE = 0;
export const SHADE_MIN = -100;
export const SHADE_MAX = 100;

// Claridad del tema (solo en "Custom"): 0 = 100% negro, 100 = 100% blanco.
export const LEVEL_MIN = 0;
export const LEVEL_MAX = 100;
export const DEFAULT_LEVEL = 12;

// Intensidad del tinte del fondo (solo en "Custom"): cuánto "copia" el fondo el
// tono elegido. 0 = gris neutro, 100 = saturación plena del acento.
export const TINT_MIN = 0;
export const TINT_MAX = 100;
export const DEFAULT_TINT = 24;

// Separación de superficies: cuánto destacan los paneles/filas sobre el fondo.
export const SURFACE_MIN = 0;
export const SURFACE_MAX = 100;
export const DEFAULT_SURFACE = 50;

// Intensidad de bordes y separadores (0 = sin bordes, 100 = muy marcados).
export const BORDER_MIN = 0;
export const BORDER_MAX = 100;
export const DEFAULT_BORDER = 55;

// Contraste del texto: rango simétrico alrededor de 0 (valor normal/legible).
// -100 tiñe el texto hacia negro total y +100 hacia blanco total, con una
// graduación suave cerca del centro.
export const TEXT_MIN = -100;
export const TEXT_MAX = 100;
export const DEFAULT_TEXT = 0;

export const DEFAULT_SETTINGS: ThemeSettings = {
  mode: DEFAULT_THEME,
  accent: DEFAULT_ACCENT,
  shade: DEFAULT_SHADE,
  level: DEFAULT_LEVEL,
  tint: DEFAULT_TINT,
  surface: DEFAULT_SURFACE,
  border: DEFAULT_BORDER,
  text: DEFAULT_TEXT,
};

// Los tres temas disponibles por defecto.
export const THEME_PRESETS: { mode: ThemeMode; label: string; description: string }[] = [
  { mode: 'original', label: 'Original', description: 'El tema original de FLAXX, sin personalizar' },
  {
    mode: 'custom',
    label: 'Custom',
    description: 'Ajusta fondo, detalles y color de acento a tu gusto',
  },
  { mode: 'dark', label: 'Dark', description: 'Fondo 100% negro; solo cambia el acento' },
];

// Colores de acento sugeridos en el selector.
export const ACCENT_PRESETS = [
  '#38bdf8', // celeste
  '#3b82f6', // azul
  '#22c55e', // verde
  '#eab308', // ámbar
  '#f97316', // naranja
  '#ef4444', // rojo
  '#ec4899', // rosa
  '#a855f7', // violeta
];

interface Rgb {
  r: number;
  g: number;
  b: number;
}

interface Hsl {
  h: number;
  s: number;
  l: number;
}

// Umbral de luminancia (WCAG) donde el texto blanco y el negro rinden igual.
// Por encima conviene texto oscuro; por debajo, texto claro.
const LIGHT_THRESHOLD = 0.179;

function clamp(n: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, n));
}

function hexToRgb(hex: string): Rgb {
  let h = hex.replace('#', '').trim();
  if (h.length === 3) h = h.split('').map((c) => c + c).join('');
  const num = parseInt(h, 16);
  return { r: (num >> 16) & 255, g: (num >> 8) & 255, b: num & 255 };
}

function rgbToHex({ r, g, b }: Rgb): string {
  const to = (n: number) => clamp(Math.round(n), 0, 255).toString(16).padStart(2, '0');
  return `#${to(r)}${to(g)}${to(b)}`;
}

// Mezcla lineal entre dos colores hex. t=0 devuelve `a`, t=1 devuelve `b`.
function mixHex(a: string, b: string, t: number): string {
  const c1 = hexToRgb(a);
  const c2 = hexToRgb(b);
  return rgbToHex({
    r: c1.r + (c2.r - c1.r) * t,
    g: c1.g + (c2.g - c1.g) * t,
    b: c1.b + (c2.b - c1.b) * t,
  });
}

function hexToHsl(hex: string): Hsl {
  const { r, g, b } = hexToRgb(hex);
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const d = max - min;
  let h = 0;
  if (d !== 0) {
    if (max === rn) h = ((gn - bn) / d) % 6;
    else if (max === gn) h = (bn - rn) / d + 2;
    else h = (rn - gn) / d + 4;
    h *= 60;
    if (h < 0) h += 360;
  }
  const l = (max + min) / 2;
  const s = d === 0 ? 0 : d / (1 - Math.abs(2 * l - 1));
  return { h, s: s * 100, l: l * 100 };
}

// Convierte HSL a hex (para poder ajustar la luminosidad y seguir mezclando).
function hslToHex(h: number, s: number, l: number): string {
  const sn = clamp(s, 0, 100) / 100;
  const ln = clamp(l, 0, 100) / 100;
  const c = (1 - Math.abs(2 * ln - 1)) * sn;
  const hp = (((h % 360) + 360) % 360) / 60;
  const x = c * (1 - Math.abs((hp % 2) - 1));
  let r = 0;
  let g = 0;
  let b = 0;
  if (hp < 1) [r, g, b] = [c, x, 0];
  else if (hp < 2) [r, g, b] = [x, c, 0];
  else if (hp < 3) [r, g, b] = [0, c, x];
  else if (hp < 4) [r, g, b] = [0, x, c];
  else if (hp < 5) [r, g, b] = [x, 0, c];
  else [r, g, b] = [c, 0, x];
  const m = ln - c / 2;
  return rgbToHex({ r: (r + m) * 255, g: (g + m) * 255, b: (b + m) * 255 });
}

// Luminancia relativa según WCAG (para medir contraste real).
function relLuminance(hex: string): number {
  const { r, g, b } = hexToRgb(hex);
  const chan = (c: number) => {
    const v = c / 255;
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * chan(r) + 0.7152 * chan(g) + 0.0722 * chan(b);
}

// Relación de contraste WCAG entre dos colores (1 .. 21).
function contrastRatio(a: string, b: string): number {
  const la = relLuminance(a);
  const lb = relLuminance(b);
  const hi = Math.max(la, lb);
  const lo = Math.min(la, lb);
  return (hi + 0.05) / (lo + 0.05);
}

// Curva de acentuación: convierte el valor lineal del slider (-100..100) en un
// factor suavizado (-1..1). Al elevar a una potencia alta, los cambios cerca del
// centro (0%) son mínimos y solo se vuelven drásticos al acercarse a los extremos.
function easeShade(t: number): number {
  const c = clamp(t, -1, 1);
  return Math.sign(c) * Math.pow(Math.abs(c), 3);
}

// Aplica la acentuación al color. En 0% conserva el color exacto; hacia +100% se
// acerca al blanco y hacia -100% al negro, con transición suave en el centro.
function shiftLightness(hex: string, shade: number): string {
  if (!shade) return hex;
  const e = easeShade(shade / SHADE_MAX);
  const { h, s, l } = hexToHsl(hex);
  const target = e >= 0 ? l + e * (100 - l) : l * (1 + e);
  return hslToHex(h, s, clamp(target, 0, 100));
}

// Texto (negro o blanco) con mayor contraste sobre un color dado.
function bestTextOn(hex: string): string {
  return contrastRatio(hex, '#ffffff') >= contrastRatio(hex, '#000000') ? '#ffffff' : '#000000';
}

// Ajusta un color hasta alcanzar el contraste mínimo sobre el fondo indicado.
// Si el fondo es claro lo oscurece y si es oscuro lo aclara, sin cambiar su tono.
function autoContrast(color: string, bg: string, min = 4.5): string {
  if (contrastRatio(color, bg) >= min) return color;
  const { h, s, l } = hexToHsl(color);
  const goDark = relLuminance(bg) > LIGHT_THRESHOLD;
  for (let i = 1; i <= 100; i++) {
    const nl = goDark ? l - i : l + i;
    if (nl < 0 || nl > 100) break;
    const candidate = hslToHex(h, s, nl);
    if (contrastRatio(candidate, bg) >= min) return candidate;
  }
  return hslToHex(h, s, goDark ? 0 : 100);
}

function normalizeHex(value: string): string {
  const v = value.trim();
  return (v.startsWith('#') ? v : `#${v}`).toLowerCase();
}

function isValidHex(value: string | null | undefined): value is string {
  return !!value && /^#?[0-9a-fA-F]{6}$/.test(value.trim());
}

// Claves de la paleta neutra que se generan dinámicamente según el tema.
const PALETTE_KEYS = [
  '--bg-base',
  '--bg-elevated',
  '--bg-surface',
  '--bg-hover',
  '--bg-active',
  '--border',
  '--border-strong',
  '--text-primary',
  '--text-secondary',
  '--text-muted',
  '--danger',
  '--scrollbar',
  '--scrollbar-hover',
  '--overlay',
];

// Paleta fija del tema "Dark": negro puro, solo varía el acento.
const DARK_PALETTE: Record<string, string> = {
  '--bg-base': '#000000',
  '--bg-elevated': '#000000',
  '--bg-surface': '#000000',
  '--bg-hover': '#0f0f0f',
  '--bg-active': '#1a1a1a',
  '--border': '#1c1c1c',
  '--border-strong': '#2c2c2c',
  '--text-primary': '#f4f5f7',
  '--text-secondary': '#9aa0ab',
  '--text-muted': '#5d626e',
  '--danger': '#f87171',
  '--scrollbar': '#1f1f1f',
  '--scrollbar-hover': '#333333',
  '--overlay': 'rgba(0, 0, 0, 0.85)',
};

// Genera la paleta neutra (fondos, bordes y textos) para un tema dado.
//  - Original: `null` (conserva los valores del CSS original).
//  - Dark: negro puro fijo.
//  - Custom: todo se deriva del acento y de los parámetros del usuario, con
//    contraste garantizado en los textos.
function buildPalette(
  mode: ThemeMode,
  accent: string,
  level: number,
  tint: number,
  surface: number,
  border: number,
  text: number
): Record<string, string> | null {
  if (mode === 'original') return null;
  if (mode === 'dark') return { ...DARK_PALETTE };

  const { h, s } = hexToHsl(accent);
  const accentSat = clamp(s, 0, 100);
  const baseL = clamp(level, LEVEL_MIN, LEVEL_MAX);

  // Claro u oscuro según la luminancia real del fondo, no del nivel bruto.
  const isLight = relLuminance(hslToHex(h, 0, baseL)) > LIGHT_THRESHOLD;

  // Intensidad del tinte (0 = gris neutro, 100 = saturación plena del acento).
  const amount = accentSat * (clamp(tint, TINT_MIN, TINT_MAX) / TINT_MAX);
  const tintSat = isLight ? amount * 0.7 : amount;
  const bgBase = hslToHex(h, tintSat, baseL);

  // Luminosidad a un desplazamiento concreto respecto al fondo.
  const shadeAt = (d: number) => hslToHex(h, tintSat, clamp(baseL + d, 0, 100));

  // Separación de superficies: escala los saltos de las superficies.
  const surfScale = 0.4 + (clamp(surface, SURFACE_MIN, SURFACE_MAX) / SURFACE_MAX) * 1.2;
  const surf = (d: number) => shadeAt(d * surfScale);

  // Intensidad de bordes: delta de luminosidad que los separa del fondo.
  const borderAmt = clamp(border, BORDER_MIN, BORDER_MAX) / BORDER_MAX;
  const borderDelta = 4 + borderAmt * 26;
  const borderStrongDelta = borderDelta + 6 + borderAmt * 12;

  // Contraste del texto: en 0% cada nivel usa su luminosidad normal (legible) y,
  // con la misma curva suave que el acento, va hacia blanco puro (+100%) o negro
  // puro (-100%). El salto solo es perceptible al acercarse a los extremos.
  const te = easeShade(clamp(text, TEXT_MIN, TEXT_MAX) / TEXT_MAX);
  const textSat = clamp(amount * 0.5, 0, 14);
  const lerpTextL = (mid: number) => (te >= 0 ? mid + te * (100 - mid) : mid * (1 + te));
  const txt = (targetL: number) => hslToHex(h, textSat, clamp(targetL, 0, 100));
  const primaryL = lerpTextL(isLight ? 16 : 88);
  const secondaryL = lerpTextL(isLight ? 42 : 62);
  const mutedL = lerpTextL(isLight ? 58 : 42);

  const base = hexToRgb(bgBase);
  return {
    '--bg-base': bgBase,
    '--bg-elevated': isLight ? surf(7) : surf(3),
    '--bg-surface': isLight ? surf(3) : surf(5),
    '--bg-hover': isLight ? surf(-6) : surf(9),
    '--bg-active': isLight ? surf(-11) : surf(14),
    '--border': isLight ? shadeAt(-borderDelta) : shadeAt(borderDelta),
    '--border-strong': isLight ? shadeAt(-borderStrongDelta) : shadeAt(borderStrongDelta),
    '--text-primary': txt(primaryL),
    '--text-secondary': txt(secondaryL),
    '--text-muted': txt(mutedL),
    '--danger': isLight
      ? autoContrast('#dc2626', bgBase, 4.5)
      : autoContrast('#f87171', bgBase, 4.5),
    '--scrollbar': isLight ? shadeAt(-borderDelta * 1.1) : shadeAt(borderDelta * 1.1),
    '--scrollbar-hover': isLight ? shadeAt(-borderStrongDelta) : shadeAt(borderStrongDelta),
    '--overlay': `rgba(${base.r}, ${base.g}, ${base.b}, 0.85)`,
  };
}

// Miniatura de previsualización de un tema (mismo cálculo que la paleta real).
export function themePreview(
  settings: ThemeSettings,
  mode: ThemeMode
): { bg: string; fg: string; sub: string; border: string } {
  if (mode === 'custom') {
    const p = buildPalette(
      'custom',
      normalizeHex(settings.accent),
      settings.level,
      settings.tint,
      settings.surface,
      settings.border,
      settings.text
    );
    if (p) {
      return {
        bg: p['--bg-base'],
        fg: p['--text-primary'],
        sub: p['--text-secondary'],
        border: p['--border'],
      };
    }
  }
  if (mode === 'dark') {
    return { bg: '#000000', fg: '#f4f5f7', sub: '#9aa0ab', border: '#1b1b1f' };
  }
  // Original (y respaldo): la paleta base del CSS.
  return { bg: '#0a0a0c', fg: '#eceef2', sub: '#989da8', border: '#22222a' };
}

// Aplica el tema, el acento y todos los ajustes de personalización al documento.
export function applyTheme(settings: ThemeSettings): void {
  const root = document.documentElement;
  const mode = settings.mode;
  root.dataset.theme = mode;

  // El tema Original ignora el acento y la acentuación personalizados.
  const isOriginal = mode === 'original';
  const safeShade = isOriginal ? 0 : clamp(settings.shade, SHADE_MIN, SHADE_MAX);
  const baseAccent = normalizeHex(isOriginal ? DEFAULT_ACCENT : settings.accent);
  // Acento con la acentuación aplicada (solo afecta al color de acento).
  const rawAccent = shiftLightness(baseAccent, safeShade);

  // Paleta neutra. El tinte del fondo se deriva del acento SIN acentuar, para que
  // al llevar la acentuación a los extremos (blanco/negro) no se pierda el matiz.
  const palette = buildPalette(
    mode,
    baseAccent,
    settings.level,
    settings.tint,
    settings.surface,
    settings.border,
    settings.text
  );
  if (palette) {
    for (const [key, value] of Object.entries(palette)) root.style.setProperty(key, value);
  } else {
    for (const key of PALETTE_KEYS) root.style.removeProperty(key);
  }

  // Fondo de referencia (el real generado) para calcular contrastes y el degradado.
  const refBg = palette ? palette['--bg-base'] : '#0a0a0c';
  const bgIsLight = relLuminance(refBg) > LIGHT_THRESHOLD;

  // Asegura solo un mínimo de visibilidad del acento sin alterar su dirección:
  // un umbral bajo evita que un acento oscuro "salte" a claro de golpe sobre
  // fondos de claridad media (lo que rompía la transición de la acentuación).
  const accentHex = autoContrast(rawAccent, refBg, 2.2);
  const accent2 = bgIsLight
    ? mixHex(accentHex, '#ffffff', 0.24)
    : mixHex(accentHex, '#000000', 0.24);
  const { r, g, b } = hexToRgb(accentHex);

  root.style.setProperty('--accent', accentHex);
  root.style.setProperty('--accent-2', accent2);
  root.style.setProperty('--accent-dim', `rgba(${r}, ${g}, ${b}, 0.14)`);
  root.style.setProperty('--on-accent', bestTextOn(accentHex));
}

// Normaliza valores antiguos guardados a los temas actuales.
function migrateMode(value: string | null): ThemeMode {
  if (value === 'original' || value === 'custom' || value === 'dark') return value;
  if (value === 'black') return 'dark'; // tema "Negro puro" anterior
  if (value === 'light') return 'custom'; // tema "Claro" anterior
  return DEFAULT_THEME;
}

// Lee y valida un número guardado dentro de un rango.
function readNumber(value: string | null, min: number, max: number, fallback: number): number {
  if (value === null || value === '' || Number.isNaN(Number(value))) return fallback;
  return clamp(Number(value), min, max);
}

// Carga los ajustes guardados y los aplica.
export async function loadTheme(): Promise<ThemeSettings> {
  const settings: ThemeSettings = { ...DEFAULT_SETTINGS };
  try {
    settings.mode = migrateMode(await settingsApi.get(THEME_KEY));

    const storedAccent = await settingsApi.get(ACCENT_KEY);
    if (isValidHex(storedAccent)) settings.accent = normalizeHex(storedAccent);

    settings.shade = readNumber(await settingsApi.get(SHADE_KEY), SHADE_MIN, SHADE_MAX, DEFAULT_SHADE);
    settings.level = readNumber(await settingsApi.get(LEVEL_KEY), LEVEL_MIN, LEVEL_MAX, DEFAULT_LEVEL);
    settings.tint = readNumber(await settingsApi.get(TINT_KEY), TINT_MIN, TINT_MAX, DEFAULT_TINT);
    settings.surface = readNumber(
      await settingsApi.get(SURFACE_KEY),
      SURFACE_MIN,
      SURFACE_MAX,
      DEFAULT_SURFACE
    );
    settings.border = readNumber(
      await settingsApi.get(BORDER_KEY),
      BORDER_MIN,
      BORDER_MAX,
      DEFAULT_BORDER
    );
    settings.text = readNumber(await settingsApi.get(TEXT_KEY), TEXT_MIN, TEXT_MAX, DEFAULT_TEXT);
  } catch {
    // Sin settings disponibles usamos los valores por defecto.
  }
  applyTheme(settings);
  return settings;
}

// Persiste y aplica los ajustes.
export async function saveTheme(settings: ThemeSettings): Promise<void> {
  const safe: ThemeSettings = {
    mode: migrateMode(settings.mode),
    accent: normalizeHex(settings.accent),
    shade: clamp(Math.round(settings.shade), SHADE_MIN, SHADE_MAX),
    level: clamp(Math.round(settings.level), LEVEL_MIN, LEVEL_MAX),
    tint: clamp(Math.round(settings.tint), TINT_MIN, TINT_MAX),
    surface: clamp(Math.round(settings.surface), SURFACE_MIN, SURFACE_MAX),
    border: clamp(Math.round(settings.border), BORDER_MIN, BORDER_MAX),
    text: clamp(Math.round(settings.text), TEXT_MIN, TEXT_MAX),
  };
  applyTheme(safe);
  await settingsApi.set(THEME_KEY, safe.mode);
  await settingsApi.set(ACCENT_KEY, safe.accent);
  await settingsApi.set(SHADE_KEY, String(safe.shade));
  await settingsApi.set(LEVEL_KEY, String(safe.level));
  await settingsApi.set(TINT_KEY, String(safe.tint));
  await settingsApi.set(SURFACE_KEY, String(safe.surface));
  await settingsApi.set(BORDER_KEY, String(safe.border));
  await settingsApi.set(TEXT_KEY, String(safe.text));
}
