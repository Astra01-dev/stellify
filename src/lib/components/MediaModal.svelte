<script lang="ts">
  import Icon from '../Icon.svelte';
  import { previewMedia } from '../stores/appState';
</script>

{#if $previewMedia}
  <div class="modal-backdrop" role="dialog" aria-modal="true">
    <div class="modal-card">
      <div class="section-header">
        <div class="inline-title">
          <Icon name={$previewMedia.isAudio ? 'music' : 'film'} size={16} />
          <h3 class="modal-title" title={$previewMedia.title}>{$previewMedia.title}</h3>
        </div>
        <button class="btn-icon danger" on:click={() => previewMedia.set(null)}>
          <Icon name="close" size={14} />
          <span>Fermer</span>
        </button>
      </div>
      {#if $previewMedia.isAudio}
        <audio controls autoplay src={$previewMedia.src} style="width: 100%;"></audio>
      {:else}
        <video controls autoplay src={$previewMedia.src} class="video-player">
          <track kind="captions" />
        </video>
      {/if}
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.72);
    backdrop-filter: blur(4px);
    display: grid;
    place-items: center;
    z-index: 100;
    padding: 20px;
  }

  .modal-card {
    background: var(--ctp-mantle);
    border: 1px solid var(--ctp-surface1);
    border-radius: 16px;
    padding: 16px;
    width: 100%;
    max-width: 680px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .modal-title {
    font-size: 0.88rem;
    color: var(--ctp-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .video-player {
    width: 100%;
    max-height: 65vh;
    border-radius: 10px;
    background: #000;
  }
</style>
