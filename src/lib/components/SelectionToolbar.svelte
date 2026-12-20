<script lang="ts">
  import { markerColors, reactionOptions } from "../annotations";
  import { t } from "../i18n";
  import type { ReactionKind } from "../types";
  import Icon from "./Icon.svelte";

  /**
   * Acciones sobre un pasaje seleccionado. En escritorio flota junto al texto;
   * en pantallas táctiles se ancla abajo, al alcance del pulgar y lejos del
   * menú de selección del sistema.
   */
  let {
    text,
    x,
    top,
    bottom,
    color,
    listenLabel,
    onHighlight,
    onUnderline,
    onNote,
    onExtract,
    onReact,
    onCopy,
    onListen,
    onLookup,
    onClose,
  }: {
    text: string;
    x: number;
    top: number;
    bottom: number;
    color: string;
    listenLabel?: string;
    onHighlight: (color: string) => void;
    onUnderline: (color: string) => void;
    onNote: () => void;
    onExtract: () => void;
    onReact: (kind: ReactionKind) => void;
    onCopy: () => void;
    onListen?: () => void;
    onLookup?: () => void;
    onClose: () => void;
  } = $props();

  /** Sale del lector para quedar por encima del minirreproductor. */
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }

  const GAP = 12;
  let width = $state(0);
  let height = $state(0);
  let reacting = $state(false);

  let left = $derived(
    Math.max(GAP, Math.min(window.innerWidth - width - GAP, x - width / 2)),
  );
  let position = $derived.by(() => {
    if (top - height - GAP >= 64) return top - height - GAP;
    return Math.min(window.innerHeight - height - GAP, bottom + GAP);
  });

  $effect(() => {
    // Un pasaje nuevo vuelve a mostrar las acciones principales.
    if (text) reacting = false;
  });
</script>

<!-- `preventDefault` en pointerdown evita que pulsar un botón borre la selección. -->
<div
  class="selection-toolbar"
  use:portal
  role="toolbar"
  tabindex="-1"
  aria-label={$t("reader.selectionActions")}
  style:--x={`${left}px`}
  style:--y={`${position}px`}
  bind:offsetWidth={width}
  bind:offsetHeight={height}
  onpointerdown={(event) => event.preventDefault()}
>
  <div class="row colors">
    {#each markerColors as item (item.value)}
      <button
        class="swatch"
        class:selected={item.value === color}
        aria-label={$t("reader.highlightWith", { color: $t(item.name).toLowerCase() })}
        title={$t("reader.highlightWith", { color: $t(item.name).toLowerCase() })}
        onclick={() => onHighlight(item.value)}
      >
        <span style:background={item.value}></span>
      </button>
    {/each}
    <button class="close" aria-label={$t("common.close")} onclick={onClose}>
      <Icon name="close" size={15} />
    </button>
  </div>

  {#if reacting}
    <div class="row actions">
      <button onclick={() => (reacting = false)} aria-label={$t("common.back")}>
        <span class="glyph" aria-hidden="true">←</span>
      </button>
      {#each reactionOptions as item (item.kind)}
        <button onclick={() => onReact(item.kind)}>
          <span class="glyph" aria-hidden="true">{item.emoji}</span>
          <small>{$t(item.label)}</small>
        </button>
      {/each}
    </div>
  {:else}
    <div class="row actions">
      <button onclick={() => onUnderline(color)}>
        <span class="glyph underline" style:--line={color} aria-hidden="true">U</span>
        <small>{$t("reader.underline")}</small>
      </button>
      <button onclick={onNote}>
        <Icon name="edit" size={17} /><small>{$t("reader.note")}</small>
      </button>
      <button onclick={onExtract}>
        <Icon name="bookmark" size={17} /><small>{$t("annot.saveQuote")}</small>
      </button>
      <button onclick={() => (reacting = true)}>
        <span class="glyph" aria-hidden="true">☺</span>
        <small>{$t("annot.react")}</small>
      </button>
      <button onclick={onCopy}>
        <Icon name="list" size={17} /><small>{$t("annot.copy")}</small>
      </button>
      {#if onListen}
        <button onclick={onListen}>
          <Icon name="headphones" size={17} />
          <small>{listenLabel ?? $t("reader.listen")}</small>
        </button>
      {/if}
      {#if onLookup}
        <button onclick={onLookup}>
          <Icon name="search" size={17} /><small>{$t("reader.termAction")}</small>
        </button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .selection-toolbar {
    position: fixed;
    top: var(--y);
    left: var(--x);
    z-index: 65;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px;
    border: 1px solid var(--border);
    border-radius: 16px;
    background: var(--surface);
    box-shadow: var(--shadow-lg);
    user-select: none;
    -webkit-user-select: none;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .colors {
    padding-bottom: 4px;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
  }

  button {
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }

  .swatch,
  .close {
    display: grid;
    place-items: center;
    width: 34px;
    min-width: 34px;
    height: 34px;
    min-height: 34px;
    padding: 0;
    border-radius: 50%;
  }

  .swatch span {
    width: 22px;
    height: 22px;
    border: 1px solid color-mix(in srgb, #000 20%, transparent);
    border-radius: 50%;
  }

  .swatch.selected span {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .close {
    margin-left: auto;
    color: var(--muted);
  }

  .actions button {
    display: flex;
    flex: 1 0 auto;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 3px;
    min-width: 52px;
    min-height: 46px;
    padding: 4px 8px;
    border-radius: 10px;
  }

  .actions small {
    color: var(--muted);
    font-size: 0.64rem;
    white-space: nowrap;
  }

  .glyph {
    height: 17px;
    font-size: 1rem;
    line-height: 17px;
  }

  .underline {
    border-bottom: 3px solid var(--line);
    font-size: 0.86rem;
    font-weight: 650;
    line-height: 14px;
  }

  button:hover {
    background: var(--surface-2);
  }

  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  @media (max-width: 900px) {
    .selection-toolbar {
      top: auto;
      right: 8px;
      bottom: calc(8px + var(--safe-bottom));
      left: 8px;
      padding: 8px 8px 6px;
    }

    .colors {
      justify-content: space-between;
    }

    .swatch,
    .close {
      width: 40px;
      min-width: 36px;
      height: 44px;
      flex: 1 1 36px;
    }

    .swatch span {
      width: 26px;
      height: 26px;
    }

    .actions {
      overflow-x: auto;
      scrollbar-width: none;
    }

    .actions button {
      flex: 1 1 auto;
      min-width: 0;
      min-height: 50px;
      padding-inline: 2px;
    }

    .actions small {
      font-size: 0.6rem;
    }
  }

  .actions::-webkit-scrollbar {
    display: none;
  }
</style>
