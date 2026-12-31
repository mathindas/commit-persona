<script lang="ts">
  import { tick, type Snippet } from "svelte";
  let {
    title,
    disabled = false,
    kind,
    trigger,
    children,
    description,
  }: {
    title: string;
    disabled?: boolean;
    kind: "picker" | "more";
    trigger: Snippet;
    children: Snippet<[() => void]>;
    description?: string;
  } = $props();
  const id = $props.id();
  let button: HTMLButtonElement;
  let panel: HTMLDivElement;
  let opened = $state(false);
  function dismiss() {
    if (panel.matches(":popover-open")) panel.hidePopover();
    button.focus({ preventScroll: true });
  }
  function place() {
    const rect = button.getBoundingClientRect();
    if (kind === "picker")
      panel.style.width = Math.max(364, Math.round(rect.width)) + "px";
    const width = panel.offsetWidth;
    const spaceBelow = window.innerHeight - rect.bottom - 14;
    const spaceAbove = rect.top - 14;
    const above =
      spaceBelow <
        Math.min(panel.scrollHeight, kind === "picker" ? 330 : 185) &&
      spaceAbove > spaceBelow;
    panel.style.maxHeight =
      Math.floor(Math.max(100, above ? spaceAbove : spaceBelow)) + "px";
    panel.style.left =
      Math.max(8, Math.min(rect.right - width, window.innerWidth - width - 8)) +
      "px";
    panel.style.top = above ? "auto" : Math.round(rect.bottom + 6) + "px";
    panel.style.bottom = above
      ? Math.round(window.innerHeight - rect.top + 6) + "px"
      : "auto";
  }
  async function toggle() {
    opened = panel.matches(":popover-open");
    if (!opened) return;
    await tick();
    if (!opened) return;
    panel.style.maxHeight = "";
    place();
    panel
      .querySelector<HTMLElement>("input,button:enabled")
      ?.focus({ preventScroll: true });
  }
  $effect(() => {
    if (!opened) return;
    const onScroll = (e: Event) => {
      if (!panel.contains(e.target as Node) && panel.matches(":popover-open"))
        panel.hidePopover();
    };
    window.addEventListener("resize", place);
    document.addEventListener("scroll", onScroll, true);
    return () => {
      window.removeEventListener("resize", place);
      document.removeEventListener("scroll", onScroll, true);
    };
  });
</script>

<button
  type="button"
  bind:this={button}
  aria-label={title}
  title={description ?? title}
  aria-expanded={opened}
  aria-controls={id}
  onkeydown={(e) => {
    if (kind === "picker" && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
      e.preventDefault();
      panel.showPopover();
    }
  }}
  class={kind === "picker" ? "account-trigger" : "icon more"}
  {disabled}
  popovertarget={id}
>
  {@render trigger()}
</button>
<div
  bind:this={panel}
  {id}
  class={["flyout", kind]}
  role="group"
  aria-label={title}
  popover="auto"
  ontoggle={toggle}
>
  {#if opened}{@render children(dismiss)}{/if}
</div>
