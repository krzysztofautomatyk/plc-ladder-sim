<script lang="ts" module>
  import { ICONS } from "./icons/carbon";

  export type IconName = keyof typeof ICONS;
</script>

<script lang="ts">
  /** An icon of IBM Carbon in the colour of the text. The list of them is in `scripts/carbon.mjs`. */

  interface Props {
    name: IconName;
    size?: number;
    class?: string;
  }

  let { name, size = 16, class: className = "" }: Props = $props();
</script>

<!-- The markup is part of the build, never input. -->
<svg class="icon {className}" width={size} height={size} viewBox="0 0 32 32" fill="currentColor" aria-hidden="true"
  >{@html ICONS[name]}</svg
>

<style>
  .icon {
    display: inline-block;
    flex-shrink: 0;
    vertical-align: middle;
  }
</style>
