<script lang="ts">
  import { DOOICONS, type DooiconName } from './icons';

  export let name: DooiconName;
  export let size = 16;
  export let className = '';
</script>

<span
  class="doo-icon {className}"
  style="width: {size}px; height: {size}px;"
  aria-hidden="true"
>
  {@html DOOICONS[name]}
</span>

<style>
  .doo-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    line-height: 0;
  }

  .doo-icon :global(svg) {
    width: 100%;
    height: 100%;
  }
</style>
