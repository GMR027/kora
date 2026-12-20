<script lang="ts">
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import {
    errorMessage,
    libraryCoverCandidates,
    libraryReplaceCover,
    librarySetCover,
  } from "../api";
  import { t, translate } from "../i18n";
  import { discardImportSource, stageImportSource } from "../importSource";
  import { notifySuccess } from "../toast";
  import type { BookSummary, CoverCandidate } from "../types";
  import Icon from "./Icon.svelte";
  import Spinner from "./Spinner.svelte";

  let {
    book,
    onClose,
    onSaved,
  }: {
    book: BookSummary;
    onClose: () => void;
    onSaved: (book: BookSummary) => void;
  } = $props();

  let candidates = $state<CoverCandidate[]>([]);
  let loading = $state(true);
  let saving = $state<string | null>(null);
  let error = $state<string | null>(null);
  let dialogEl = $state<HTMLElement | null>(null);

  let fromBook = $derived(candidates.filter((item) => item.kind !== "design"));
  let designs = $derived(candidates.filter((item) => item.kind === "design"));

  $effect(() => {
    const target = book;
    let active = true;
    loading = true;
    dialogEl?.focus();
    void (async () => {
      try {
        let found = await libraryCoverCandidates(target.id);
        if (target.format === "pdf" && !found.some((item) => item.kind === "page")) {
          const { renderPdfCovers } = await import("../pdfCovers");
          const pages = await renderPdfCovers(target.id).catch(() => []);
          found = [
            ...pages.map((preview, position): CoverCandidate => ({
              id: preview,
              kind: "page",
              position,
              preview,
            })),
            ...found,
          ];
        }
        if (active) candidates = found;
      } catch (cause) {
        if (active) error = errorMessage(cause);
      } finally {
        if (active) loading = false;
      }
    })();
    return () => {
      active = false;
    };
  });

  async function apply(id: string, save: () => Promise<BookSummary>) {
    if (saving) return;
    saving = id;
    error = null;
    try {
      const updated = await save();
      notifySuccess(translate("covers.saved"), updated.title);
      onSaved(updated);
      onClose();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      saving = null;
    }
  }

  async function chooseFile() {
    try {
      const selected = await openDialog({
        multiple: false,
        filters: [{ name: "Imagen", extensions: ["jpg", "jpeg", "png", "webp"] }],
      });
      if (typeof selected !== "string") return;
      await apply("file", async () => {
        const staged = stageImportSource(selected);
        try {
          return await libraryReplaceCover(book.id, staged);
        } finally {
          if (staged !== selected) discardImportSource(staged);
        }
      });
    } catch (cause) {
      error = errorMessage(cause);
    }
  }

  function label(item: CoverCandidate): string {
    const number = item.position + 1;
    if (item.kind === "design") return translate("covers.design", { number });
    if (item.kind === "page") return translate("covers.page", { number });
    return item.position === 0
      ? translate("covers.original")
      : translate("covers.image", { number });
  }
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === "Escape") onClose();
  }}
/>

{#snippet grid(items: CoverCandidate[])}
  <div class="grid">
    {#each items as item (item.id)}
      <button
        class="option"
        disabled={saving !== null}
        onclick={() => apply(item.id, () => librarySetCover(book.id, item.id))}
      >
        <span class="frame">
          <img src={item.preview} alt="" />
          {#if saving === item.id}<span class="busy"><Spinner /></span>{/if}
        </span>
        <small>{label(item)}</small>
      </button>
    {/each}
  </div>
{/snippet}

<div class="backdrop">
  <button class="scrim" aria-label={$t("common.close")} onclick={onClose}></button>
  <div
    class="sheet"
    role="dialog"
    aria-modal="true"
    aria-labelledby="cover-picker-title"
    tabindex="-1"
    bind:this={dialogEl}
  >
    <header>
      {#if book.coverPath}
        <img class="current" src={convertFileSrc(book.coverPath)} alt={$t("covers.current")} />
      {/if}
      <div>
        <h2 id="cover-picker-title">{$t("covers.title")}</h2>
        <p>{$t("covers.subtitle", { title: book.title })}</p>
      </div>
      <button class="close" aria-label={$t("common.close")} onclick={onClose}>
        <Icon name="close" size={18} />
      </button>
    </header>

    <div class="body">
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      {#if loading}
        <div class="loading"><Spinner label={$t("covers.loading")} /></div>
      {:else}
        <h3>{$t("covers.fromBook")}</h3>
        {#if fromBook.length > 0}
          {@render grid(fromBook)}
        {:else}
          <p class="hint">{$t("covers.none")}</p>
        {/if}
        {#if designs.length > 0}
          <h3>{$t("covers.designs")}</h3>
          {@render grid(designs)}
        {/if}
      {/if}
    </div>

    <footer>
      <p class="hint">{$t("covers.fileHelp")}</p>
      <button class="file" disabled={saving !== null} onclick={chooseFile}>
        <Icon name="folder" size={17} />
        {$t("covers.fromFile")}
      </button>
    </footer>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 95;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }

  .scrim {
    position: absolute;
    inset: 0;
    border: 0;
    border-radius: 0;
    background: color-mix(in srgb, #000 48%, transparent);
  }

  .sheet {
    position: relative;
    display: flex;
    flex-direction: column;
    width: min(40rem, 100%);
    max-height: min(88dvh, 48rem);
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: 22px;
    outline: 0;
    background: var(--surface);
    box-shadow: var(--shadow-lg);
  }

  header {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px 18px 12px;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
  }

  header > div {
    flex: 1;
    min-width: 0;
  }

  .current {
    width: 42px;
    height: 60px;
    border-radius: 6px;
    object-fit: cover;
    box-shadow: var(--shadow-sm);
  }

  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 1.15rem;
    font-weight: 600;
  }

  header p {
    margin: 2px 0 0;
    overflow: hidden;
    color: var(--muted);
    font-size: 0.78rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .close {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: var(--muted);
  }

  .body {
    flex: 1 1 auto;
    min-height: 0;
    padding: 6px 18px 18px;
    overflow-y: auto;
  }

  h3 {
    margin: 14px 0 10px;
    font-size: 0.82rem;
    font-weight: 650;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(104px, 1fr));
    gap: 14px 12px;
  }

  .option {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--muted);
    font: inherit;
    cursor: pointer;
  }

  .option small {
    font-size: 0.72rem;
  }

  .frame {
    position: relative;
    display: block;
    width: 100%;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface-2);
  }

  .frame img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .option:hover:not(:disabled) .frame,
  .option:focus-visible .frame {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent);
  }

  .option:focus-visible {
    outline: 0;
  }

  .busy {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--surface) 70%, transparent);
  }

  .loading {
    display: grid;
    place-items: center;
    min-height: 220px;
  }

  .hint {
    margin: 0;
    color: var(--muted);
    font-size: 0.76rem;
    line-height: 1.45;
  }

  .error {
    margin: 10px 0 0;
    color: var(--warn);
    font-size: 0.8rem;
  }

  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding: 12px 18px calc(12px + var(--safe-bottom));
    border-top: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
  }

  .file {
    display: inline-flex;
    flex: 0 0 auto;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 0 16px;
    border: 1px solid var(--accent);
    border-radius: 12px;
    background: var(--accent);
    color: var(--accent-contrast);
    font: inherit;
    font-size: 0.82rem;
    font-weight: 600;
    cursor: pointer;
  }

  @media (max-width: 640px) {
    .backdrop {
      align-items: flex-end;
      padding: 0;
    }

    .sheet {
      max-height: 90dvh;
      border-width: 1px 0 0;
      border-radius: 22px 22px 0 0;
    }

    .grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }

    footer {
      flex-direction: column;
      align-items: stretch;
    }

    .file {
      justify-content: center;
    }
  }
</style>
