<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import Icon from '../Icon.svelte';

  export let activeTasksCount = 0;

  const appWindow = getCurrentWindow();
  let logoError = false;
  const logoSrc = '/images/app-icon.png';

  async function handleMinimize() {
    await appWindow.minimize();
  }

  async function handleToggleMaximize() {
    await appWindow.toggleMaximize();
  }

  async function handleSmartClose() {
    if (activeTasksCount > 0) {
      await appWindow.hide();
    } else {
      await appWindow.close();
    }
  }
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="titlebar-left" data-tauri-drag-region>
    {#if !logoError}
      <img src={logoSrc} alt="Stellify" class="title-logo" on:error={() => (logoError = true)} />
    {:else}
      <span class="title-badge-icon"><Icon name="sparkle" size={13} /></span>
    {/if}
    <span class="title-text" data-tauri-drag-region>Stellify</span>
    <span class="title-tag" data-tauri-drag-region>STUDIO</span>
  </div>

  <div class="window-controls">
    <button class="win-btn" title="Réduire" on:click={handleMinimize}>
      <Icon name="minimize" size={14} />
    </button>
    <button class="win-btn" title="Agrandir / Restaurer" on:click={handleToggleMaximize}>
      <Icon name="maximize" size={13} />
    </button>
    <button
      class="win-btn close"
      title={activeTasksCount > 0 ? 'Masquer dans la zone de notification' : 'Fermer'}
      on:click={handleSmartClose}
    >
      <Icon name="close" size={15} />
    </button>
  </div>
</header>

<style>
  .titlebar {
    height: 38px;
    background: var(--ctp-crust);
    border-bottom: 1px solid var(--ctp-surface0);
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding-left: 14px;
    user-select: none;
    position: sticky;
    top: 0;
    z-index: 50;
  }

  .titlebar-left {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .title-logo {
    height: 18px;
    width: auto;
    border-radius: 4px;
  }

  .title-badge-icon {
    width: 20px;
    height: 20px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--ctp-mauve) 18%, transparent);
    color: var(--ctp-mauve);
    display: grid;
    place-items: center;
  }

  .title-text {
    font-size: 0.82rem;
    font-weight: 800;
    letter-spacing: 0.02em;
    color: var(--ctp-text);
  }

  .title-tag {
    font-size: 0.62rem;
    font-weight: 800;
    letter-spacing: 0.08em;
    padding: 1px 6px;
    border-radius: 4px;
    background: var(--ctp-surface0);
    color: var(--ctp-subtext0);
  }

  .window-controls {
    display: flex;
    align-items: stretch;
    height: 38px;
  }

  .win-btn {
    width: 44px;
    height: 38px;
    padding: 0;
    margin: 0;
    border: none;
    background: transparent;
    color: var(--ctp-subtext0);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: background 0.15s ease, color 0.15s ease;
  }

  .win-btn:hover {
    background: var(--ctp-surface0);
    color: var(--ctp-text);
  }

  .win-btn.close:hover {
    background: var(--ctp-red);
    color: var(--ctp-crust);
  }
</style>
