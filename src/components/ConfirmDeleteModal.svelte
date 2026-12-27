<script lang="ts">
  interface Props {
    title: string;
    message: string;
    confirmLabel?: string;
    onConfirm: () => void;
    onClose: () => void;
  }

  let {
    title,
    message,
    confirmLabel = 'Eliminar del dispositivo',
    onConfirm,
    onClose,
  }: Props = $props();

  let busy = $state(false);

  async function confirm() {
    if (busy) return;
    busy = true;
    try {
      await onConfirm();
    } finally {
      busy = false;
    }
  }
</script>

<div class="backdrop" role="presentation" onclick={onClose}>
  <div
    class="modal"
    role="alertdialog"
    aria-modal="true"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.key === 'Escape' && onClose()}
  >
    <div class="modal-head">
      <span class="warn-icon" aria-hidden="true">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
          <path d="M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0Z" />
          <line x1="12" y1="9" x2="12" y2="13" />
          <line x1="12" y1="17" x2="12.01" y2="17" />
        </svg>
      </span>
      <h2>{title}</h2>
      <button class="close-btn" onclick={onClose} aria-label="Cerrar">✕</button>
    </div>

    <div class="modal-body">
      <p>{message}</p>
      <p class="hint">Esta acción es permanente y no se puede deshacer.</p>
    </div>

    <div class="modal-foot">
      <button class="btn-secondary" onclick={onClose} disabled={busy}>Cancelar</button>
      <button class="btn-danger" onclick={confirm} disabled={busy}>
        {busy ? 'Eliminando...' : confirmLabel}
      </button>
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: var(--overlay);
    display: grid;
    place-items: center;
    z-index: 90;
  }

  .modal {
    width: min(440px, 92vw);
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    display: flex;
    flex-direction: column;
    animation: pop var(--ease-fast, 120ms ease-out);
  }

  @keyframes pop {
    from {
      opacity: 0;
      transform: translateY(6px) scale(0.98);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }

  .modal-head {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 18px;
    border-bottom: 1px solid var(--border);
  }

  .warn-icon {
    display: grid;
    place-items: center;
    color: var(--danger);
    flex-shrink: 0;
  }

  .modal-head h2 {
    margin: 0;
    flex: 1;
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .close-btn {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    color: var(--text-secondary);
  }

  .close-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .modal-body {
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .modal-body p {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-primary);
  }

  .hint {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .modal-foot {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 14px 18px;
    border-top: 1px solid var(--border);
  }

  .btn-secondary,
  .btn-danger {
    height: 32px;
    padding: 0 16px;
    font-size: 12px;
    font-weight: 600;
  }

  .btn-secondary {
    background: var(--bg-surface);
    border: 1px solid var(--border-strong);
    color: var(--text-primary);
  }

  .btn-secondary:hover:not(:disabled) {
    border-color: var(--accent);
    background: var(--bg-hover);
  }

  .btn-danger {
    background: var(--danger);
    border: 1px solid var(--danger);
    color: #0a0a0c;
    transition: filter var(--ease-fast);
  }

  .btn-danger:hover:not(:disabled) {
    filter: brightness(1.1);
  }

  .btn-secondary:disabled,
  .btn-danger:disabled {
    opacity: 0.55;
    cursor: default;
  }
</style>
