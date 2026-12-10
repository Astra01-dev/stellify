<script lang="ts">
  import Icon from '../Icon.svelte';

  export let activeTab: 'downloader' | 'history' | 'settings';
  export let activeTasksCount = 0;
  export let historyCount = 0;

  let logoError = false;
  const logoSrc = '/images/app-icon.png';
</script>

<section class="hero-header">
  <div class="brand-block">
    <div class="brand-emblem">
      {#if !logoError}
        <img src={logoSrc} alt="Stellify" class="brand-logo" on:error={() => (logoError = true)} />
      {:else}
        <Icon name="sparkle" size={20} />
      {/if}
    </div>
    <div>
      <h1>Stellify</h1>
      <p class="subtitle">Extraction média haute vitesse • Multi-plateforme & Audio HD</p>
    </div>
  </div>

  <nav class="segmented-nav" aria-label="Navigation principale">
    <button class:active={activeTab === 'downloader'} on:click={() => (activeTab = 'downloader')}>
      <Icon name="download" size={15} />
      <span>File</span>
      {#if activeTasksCount > 0}
        <span class="nav-count">{activeTasksCount}</span>
      {/if}
    </button>
    <button class:active={activeTab === 'history'} on:click={() => (activeTab = 'history')}>
      <Icon name="history" size={15} />
      <span>Historique</span>
      {#if historyCount > 0}
        <span class="nav-count muted">{historyCount}</span>
      {/if}
    </button>
    <button class:active={activeTab === 'settings'} on:click={() => (activeTab = 'settings')}>
      <Icon name="settings" size={15} />
      <span>Paramètres</span>
    </button>
  </nav>
</section>

<style>
  .hero-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    background: var(--ctp-mantle);
    padding: 14px 18px;
    border-radius: 16px;
    border: 1px solid var(--ctp-surface0);
  }

  .brand-block {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .brand-emblem {
    width: 40px;
    height: 40px;
    border-radius: 11px;
    overflow: hidden;
    display: grid;
    place-items: center;
    flex-shrink: 0;
    box-shadow: 0 4px 14px color-mix(in srgb, var(--ctp-mauve) 28%, transparent);
  }

  .brand-logo {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  h1 {
    font-size: 1.08rem;
    font-weight: 800;
    letter-spacing: -0.01em;
    color: var(--ctp-text);
  }

  .subtitle {
    font-size: 0.76rem;
    color: var(--ctp-subtext0);
    margin-top: 1px;
  }

  .segmented-nav {
    display: flex;
    gap: 4px;
    background: var(--ctp-crust);
    padding: 4px;
    border-radius: 11px;
    border: 1px solid var(--ctp-surface0);
  }

  .segmented-nav button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: transparent;
    border: none;
    color: var(--ctp-subtext0);
    padding: 7px 12px;
    border-radius: 8px;
    cursor: pointer;
    font-weight: 600;
    font-size: 0.82rem;
    transition: all 0.15s ease;
  }

  .segmented-nav button:hover {
    color: var(--ctp-text);
  }

  .segmented-nav button.active {
    background: var(--ctp-surface0);
    color: var(--ctp-text);
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.18);
  }

  .nav-count {
    font-size: 0.7rem;
    font-weight: 800;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--ctp-mauve);
    color: var(--ctp-crust);
  }

  .nav-count.muted {
    background: var(--ctp-surface1);
    color: var(--ctp-text);
  }
</style>
