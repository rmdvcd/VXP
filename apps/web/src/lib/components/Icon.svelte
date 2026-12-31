<script lang="ts">
  import { iconPaths, iconStrokeWidth, resolveIconName } from '#lib/iconCatalog.ts';

  interface Props {
    name?: string;
    size?: number;
  }

  let { name = 'box', size = 20 }: Props = $props();
  let resolved = $derived(resolveIconName(name));
  let path = $derived(iconPaths[resolved]);
</script>

<svg
  class="icon vxp-icon"
  data-icon-name={resolved}
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width={iconStrokeWidth}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"
>
  <path d={path} />
</svg>
