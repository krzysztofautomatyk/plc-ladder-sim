<script lang="ts">
  /**
   * The one button with a text. Without `kind` it is a secondary button; in bars and tables it gets small and loses its
   * frame (src/app/styles/pages.css). Everything else goes to the element: `title`, `disabled`, `onclick`, `aria-*`.
   */
  import type { HTMLButtonAttributes } from "svelte/elements";

  interface Props extends HTMLButtonAttributes {
    /** `primary`: the main action, one in each place. `run` and `stop` only for the PLC, `danger` for what cannot be undone. */
    kind?: "primary" | "run" | "stop" | "danger";
    /** Switched on: a view or a mode that is shown now. */
    active?: boolean;
  }
  let { kind, active = false, type = "button", class: extra, children, ...rest }: Props = $props();
</script>

<button {type} class={["tia-btn", kind && `tia-btn-${kind}`, { active }, extra]} {...rest}>{@render children?.()}</button>
