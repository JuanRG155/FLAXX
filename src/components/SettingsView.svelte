<script lang="ts">
  import {
    ACCENT_PRESETS,
    BORDER_MAX,
    BORDER_MIN,
    LEVEL_MAX,
    LEVEL_MIN,
    SHADE_MAX,
    SHADE_MIN,
    SURFACE_MAX,
    SURFACE_MIN,
    TEXT_MAX,
    TEXT_MIN,
    THEME_PRESETS,
    TINT_MAX,
    TINT_MIN,
    themePreview,
    type ThemeMode,
    type ThemeSettings,
  } from '../lib/theme';

  interface Props {
    settings: ThemeSettings;
    onChange: (settings: ThemeSettings) => void;
  }

  let { settings, onChange }: Props = $props();

  const mode = $derived(settings.mode);

  // En "Original" no se puede personalizar nada; en "Dark" solo el acento.
  const accentDisabled = $derived(mode === 'original');
  // El fondo y los detalles solo se editan en "Custom".
  const customDisabled = $derived(mode !== 'custom');

  // Devuelve una copia de los ajustes con los campos indicados cambiados.
  function patch(part: Partial<ThemeSettings>) {
    onChange({ ...settings, ...part });
  }

  // Miniatura que refleja el tono y la claridad reales de cada tema.
  const tile = (m: ThemeMode) => themePreview(settings, m);

  function sameColor(a: string, b: string): boolean {
    return a.toLowerCase() === b.toLowerCase();
  }
</script>

<div class="content-view">
  <div class="view-header">
    <div>
      <h1>Apariencia</h1>
      <p class="subtitle">Personaliza el tema y el color de FLAXX</p>
    </div>
  </div>

  <div class="settings-scroll">
    <section class="setting-group">
      <div class="group-title">Tema base</div>
      <div class="theme-grid">
        {#each THEME_PRESETS as preset (preset.mode)}
          <button
            class={['theme-card', mode === preset.mode && 'active']}
            onclick={() => patch({ mode: preset.mode })}
          >
            <div
              class="theme-preview"
              style="background:{tile(preset.mode).bg}; border-color:{tile(preset.mode).border};"
            >
              <span class="pv-bar"></span>
              <span class="pv-line" style="background:{tile(preset.mode).fg}; width:60%"></span>
              <span class="pv-line" style="background:{tile(preset.mode).sub}; width:40%"></span>
            </div>
            <div class="theme-meta">
              <span class="theme-name">
                {preset.label}
                {#if mode === preset.mode}<span class="theme-check">✓</span>{/if}
              </span>
              <span class="theme-desc">{preset.description}</span>
            </div>
          </button>
        {/each}
      </div>
    </section>

    <section class={['setting-group', accentDisabled && 'is-disabled']}>
      <div class="group-title">Color de acento</div>
      <div class="accent-row">
        <div class="swatches">
          {#each ACCENT_PRESETS as color (color)}
            <button
              class={['swatch', sameColor(settings.accent, color) && 'active']}
              style="background:{color}"
              title={color}
              aria-label="Color {color}"
              disabled={accentDisabled}
              onclick={() => patch({ accent: color })}
            ></button>
          {/each}
        </div>

        <label class="custom-color">
          <span>Personalizado</span>
          <input
            type="color"
            value={settings.accent}
            disabled={accentDisabled}
            oninput={(e) => patch({ accent: e.currentTarget.value })}
          />
        </label>
      </div>

      <div class="shade-row">
        <div class="shade-head">
          <span class="shade-title">Acentuación (claridad / oscuridad)</span>
          <span class="shade-value"
            >{settings.shade > 0 ? `+${settings.shade}` : settings.shade}%</span
          >
        </div>
        <input
          class="shade-slider"
          type="range"
          min={SHADE_MIN}
          max={SHADE_MAX}
          step="1"
          value={settings.shade}
          disabled={accentDisabled}
          aria-label="Claridad u oscuridad del color"
          oninput={(e) => patch({ shade: Number(e.currentTarget.value) })}
        />
        <div class="shade-scale">
          <span>Más oscuro ({SHADE_MIN}%)</span>
          <button class="shade-reset" disabled={accentDisabled} onclick={() => patch({ shade: 0 })}
            >Restablecer</button
          >
          <span>Más claro (+{SHADE_MAX}%)</span>
        </div>
      </div>
    </section>

    <section class={['setting-group', customDisabled && 'is-disabled']}>
      <div class="group-title">Fondo</div>
      <div class="shade-row">
        <div class="shade-head">
          <span class="shade-title">Claridad (negro ↔ blanco)</span>
          <span class="shade-value">{settings.level}%</span>
        </div>
        <input
          class="shade-slider"
          type="range"
          min={LEVEL_MIN}
          max={LEVEL_MAX}
          step="1"
          value={settings.level}
          disabled={customDisabled}
          aria-label="Claridad del tema"
          oninput={(e) => patch({ level: Number(e.currentTarget.value) })}
        />
        <div class="shade-scale">
          <span>100% negro ({LEVEL_MIN})</span>
          <span>100% blanco ({LEVEL_MAX})</span>
        </div>
      </div>

      <div class="shade-row">
        <div class="shade-head">
          <span class="shade-title">Intensidad del color de fondo</span>
          <span class="shade-value">{settings.tint}%</span>
        </div>
        <input
          class="shade-slider"
          type="range"
          min={TINT_MIN}
          max={TINT_MAX}
          step="1"
          value={settings.tint}
          disabled={customDisabled}
          aria-label="Intensidad del color de fondo"
          oninput={(e) => patch({ tint: Number(e.currentTarget.value) })}
        />
        <div class="shade-scale">
          <span>Gris neutro ({TINT_MIN})</span>
          <span>Color intenso ({TINT_MAX})</span>
        </div>
      </div>
    </section>

    <section class={['setting-group', customDisabled && 'is-disabled']}>
      <div class="group-title">Detalles y legibilidad</div>
      <div class="shade-row">
        <div class="shade-head">
          <span class="shade-title">Separación de superficies</span>
          <span class="shade-value">{settings.surface}%</span>
        </div>
        <input
          class="shade-slider"
          type="range"
          min={SURFACE_MIN}
          max={SURFACE_MAX}
          step="1"
          value={settings.surface}
          disabled={customDisabled}
          aria-label="Separación de superficies"
          oninput={(e) => patch({ surface: Number(e.currentTarget.value) })}
        />
        <div class="shade-scale">
          <span>Planas ({SURFACE_MIN})</span>
          <span>Muy marcadas ({SURFACE_MAX})</span>
        </div>
      </div>

      <div class="shade-row">
        <div class="shade-head">
          <span class="shade-title">Intensidad de bordes</span>
          <span class="shade-value">{settings.border}%</span>
        </div>
        <input
          class="shade-slider"
          type="range"
          min={BORDER_MIN}
          max={BORDER_MAX}
          step="1"
          value={settings.border}
          disabled={customDisabled}
          aria-label="Intensidad de bordes"
          oninput={(e) => patch({ border: Number(e.currentTarget.value) })}
        />
        <div class="shade-scale">
          <span>Sin bordes ({BORDER_MIN})</span>
          <span>Muy marcados ({BORDER_MAX})</span>
        </div>
      </div>

      <div class="shade-row">
        <div class="shade-head">
          <span class="shade-title">Contraste del texto (negro ↔ blanco)</span>
          <span class="shade-value"
            >{settings.text > 0 ? `+${settings.text}` : settings.text}%</span
          >
        </div>
        <input
          class="shade-slider"
          type="range"
          min={TEXT_MIN}
          max={TEXT_MAX}
          step="1"
          value={settings.text}
          disabled={customDisabled}
          aria-label="Contraste del texto"
          oninput={(e) => patch({ text: Number(e.currentTarget.value) })}
        />
        <div class="shade-scale">
          <span>Negro ({TEXT_MIN}%)</span>
          <button class="shade-reset" disabled={customDisabled} onclick={() => patch({ text: 0 })}
            >Restablecer</button
          >
          <span>Blanco (+{TEXT_MAX}%)</span>
        </div>
      </div>
    </section>

    <div class="accent-preview">
      <span class="preview-label">
        {#if mode === 'original'}
          Tema original de FLAXX: todas las opciones de personalización están deshabilitadas.
        {:else if mode === 'dark'}
          Fondo 100% negro; solo puedes ajustar el color de acento.
        {:else}
          Ajusta el fondo, los detalles (superficies, bordes, texto) y el color de acento.
        {/if}
      </span>
      <div class="preview-bar"></div>
    </div>
  </div>
</div>

<style>
  .content-view {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 18px 22px 0;
    animation: viewEnter 160ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .view-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding-bottom: 14px;
    border-bottom: 1px solid var(--border);
  }

  h1 {
    margin: 0;
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }

  .subtitle {
    margin: 3px 0 0;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .settings-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 20px 0;
    display: flex;
    flex-direction: column;
    gap: 28px;
  }

  .setting-group {
    display: flex;
    flex-direction: column;
    gap: 12px;
    transition: opacity var(--ease-fast);
  }

  /* Las opciones no disponibles en el tema activo se atenúan y se bloquean. */
  .setting-group.is-disabled {
    opacity: 0.45;
    pointer-events: none;
  }

  .group-title {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--text-muted);
  }

  .theme-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 12px;
  }

  .theme-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 10px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    text-align: left;
    transition: border-color var(--ease-fast), background-color var(--ease-fast);
  }

  .theme-card:hover {
    border-color: var(--border-strong);
  }

  .theme-card.active {
    border-color: var(--accent);
    background: var(--accent-dim);
  }

  .theme-preview {
    height: 74px;
    border: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 7px;
    padding: 0 12px;
  }

  .pv-bar {
    width: 26px;
    height: 5px;
    background: var(--accent-grad);
  }

  .pv-line {
    height: 5px;
    display: block;
  }

  .theme-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .theme-name {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .theme-check {
    color: var(--accent);
  }

  .theme-desc {
    font-size: 11px;
    color: var(--text-secondary);
  }

  .accent-row {
    display: flex;
    align-items: center;
    gap: 20px;
    flex-wrap: wrap;
  }

  .swatches {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    /* Espacio para que el outline del color activo no quede recortado. */
    padding: 4px;
  }

  .swatch {
    width: 30px;
    height: 30px;
    border: 1px solid var(--border-strong);
    outline: 2px solid transparent;
    outline-offset: 2px;
    transition: outline-color var(--ease-fast);
  }

  .swatch:hover {
    outline-color: var(--border-strong);
  }

  .swatch.active {
    outline-color: var(--accent);
  }

  .custom-color {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .custom-color input[type='color'] {
    width: 34px;
    height: 30px;
    padding: 0;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    cursor: pointer;
  }

  .accent-preview {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
  }

  .shade-row {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
  }

  .shade-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .shade-title {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .shade-value {
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 600;
    color: var(--accent);
    min-width: 32px;
    text-align: right;
  }

  .shade-slider {
    -webkit-appearance: none;
    appearance: none;
    width: 100%;
    height: 4px;
    background: var(--bg-active);
    cursor: pointer;
  }

  .shade-slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 12px;
    height: 16px;
    background: var(--accent-grad);
    border: none;
  }

  .shade-slider::-moz-range-thumb {
    width: 12px;
    height: 16px;
    background: var(--accent);
    border: none;
  }

  .shade-scale {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: 11px;
    color: var(--text-muted);
  }

  .shade-reset {
    font-size: 11px;
    color: var(--text-secondary);
    transition: color var(--ease-fast);
  }

  .shade-reset:hover {
    color: var(--accent);
  }

  .preview-label {
    font-size: 11px;
    color: var(--text-muted);
  }

  .preview-bar {
    height: 14px;
    background: var(--accent-grad);
  }
</style>
