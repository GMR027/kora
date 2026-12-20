<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { t } from "../i18n";
  import type { BookSummary } from "../types";
  import Icon from "./Icon.svelte";

  /** Estantería del lector: lo que se ve antes de abrir un libro. */
  let {
    books,
    opening = false,
    onOpen,
  }: {
    books: BookSummary[];
    opening?: boolean;
    onOpen: (id: string) => void;
  } = $props();

  let query = $state("");
  let broken = $state<Record<string, boolean>>({});

  let current = $derived(
    books
      .filter((book) => book.progress > 0.001 && book.progress < 0.995)
      .sort((left, right) =>
        (right.lastReadAt ?? right.addedAt).localeCompare(left.lastReadAt ?? left.addedAt),
      )
      .slice(0, 3),
  );
  let matches = $derived.by(() => {
    const needle = fold(query.trim());
    return needle
      ? books.filter((book) => fold(`${book.title} ${book.author ?? ""}`).includes(needle))
      : books;
  });

  function fold(value: string): string {
    return value
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLocaleLowerCase();
  }
</script>

{#snippet cover(book: BookSummary)}
  {#if book.coverPath && !broken[book.id]}
    <img
      src={convertFileSrc(book.coverPath)}
      alt=""
      loading="lazy"
      onerror={() => (broken = { ...broken, [book.id]: true })}
    />
  {:else}
    <span class="placeholder">{book.title}</span>
  {/if}
{/snippet}

<div class="shelf">
  <div class="inner">
    <h1>{$t("reader.shelfTitle")}</h1>

    {#if books.length === 0}
      <p class="hint">{$t("reader.noBooks")}</p>
    {:else}
      {#if current.length > 0 && !query}
        <h2>{$t("reader.shelfContinue")}</h2>
        <div class="current">
          {#each current as book (book.id)}
            <button class="resume" disabled={opening} onclick={() => onOpen(book.id)}>
              <span class="cover">{@render cover(book)}</span>
              <span class="copy">
                <strong>{book.title}</strong>
                <span>{book.author ?? $t("reader.unknownAuthor")}</span>
                <span class="track" aria-hidden="true">
                  <i style:width={`${Math.round(book.progress * 100)}%`}></i>
                </span>
                <small>{$t("reader.bookProgress", { percent: Math.round(book.progress * 100) })}</small>
              </span>
            </button>
          {/each}
        </div>
      {/if}

      <div class="library-head">
        <h2>{$t("reader.shelfAll")}</h2>
        <label>
          <Icon name="search" size={16} />
          <input
            type="search"
            bind:value={query}
            placeholder={$t("reader.shelfSearch")}
            aria-label={$t("reader.shelfSearch")}
          />
        </label>
      </div>
      {#if matches.length === 0}
        <p class="hint">{$t("reader.shelfNoMatch")}</p>
      {/if}
      <div class="grid">
        {#each matches as book (book.id)}
          <button class="book" disabled={opening} onclick={() => onOpen(book.id)}>
            <span class="cover">{@render cover(book)}</span>
            <strong>{book.title}</strong>
            <small>{book.author ?? $t("reader.unknownAuthor")}</small>
          </button>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .shelf {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }

  .inner {
    max-width: 1080px;
    margin: 0 auto;
    padding: 32px 32px 64px;
  }

  h1 {
    margin: 0 0 24px;
    font-family: var(--font-display);
    font-size: 1.9rem;
    font-weight: 500;
    letter-spacing: -0.02em;
    text-wrap: balance;
  }

  h2 {
    margin: 0;
    font-size: 0.95rem;
    font-weight: 650;
  }

  button {
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .current {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: 14px;
    margin: 12px 0 34px;
  }

  .resume {
    display: flex;
    gap: 14px;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: 16px;
    background: var(--surface);
  }

  .resume:hover {
    border-color: var(--accent-line);
  }

  .resume .cover {
    flex: 0 0 68px;
  }

  .copy {
    display: flex;
    flex: 1;
    flex-direction: column;
    justify-content: center;
    gap: 4px;
    min-width: 0;
    color: var(--muted);
    font-size: 0.78rem;
  }

  .copy strong {
    display: -webkit-box;
    overflow: hidden;
    color: var(--text);
    font-size: 0.92rem;
    line-height: 1.3;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .track {
    height: 4px;
    margin-top: 4px;
    overflow: hidden;
    border-radius: 999px;
    background: var(--surface-3);
  }

  .track i {
    display: block;
    height: 100%;
    background: var(--accent);
  }

  .cover {
    display: block;
    width: 100%;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border-radius: 8px;
    background: var(--surface-3);
    box-shadow: var(--shadow-sm);
  }

  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .placeholder {
    display: grid;
    height: 100%;
    place-items: center;
    padding: 8px;
    color: var(--muted);
    font-family: var(--font-display);
    font-size: 0.76rem;
    text-align: center;
  }

  .library-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 16px;
  }

  .library-head label {
    display: flex;
    flex: 0 1 320px;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
    color: var(--muted);
  }

  .library-head label:focus-within {
    border-color: var(--accent);
  }

  .library-head input:not([type="checkbox"]):not([type="radio"]):not([type="range"]) {
    width: 100%;
    min-width: 0;
    min-height: 42px;
    padding: 0;
    border: 0;
    outline: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 0.84rem;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
    gap: 24px 18px;
  }

  .book {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
    padding: 0;
  }

  .book .cover {
    margin-bottom: 6px;
    transition: transform 160ms ease;
  }

  .book:hover .cover {
    transform: translateY(-3px);
  }

  .book strong {
    display: -webkit-box;
    overflow: hidden;
    font-size: 0.82rem;
    line-height: 1.3;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .book small,
  .hint {
    color: var(--muted);
    font-size: 0.74rem;
  }

  button:focus-visible {
    border-radius: 10px;
    outline: 2px solid var(--accent);
    outline-offset: 3px;
  }

  @media (prefers-reduced-motion: reduce) {
    .book .cover {
      transition: none;
    }
  }

  @media (max-width: 640px) {
    .inner {
      padding: 20px 16px 40px;
    }

    h1 {
      margin-bottom: 18px;
      font-size: 1.55rem;
    }

    .library-head label {
      flex: 1 0 100%;
    }

    .grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 18px 12px;
    }
  }
</style>
