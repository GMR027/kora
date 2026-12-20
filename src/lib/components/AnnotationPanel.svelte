<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { save } from "@tauri-apps/plugin-dialog";
  import { onDestroy } from "svelte";
  import {
    addNote,
    addVoiceNote,
    cancelVoiceNoteRecording,
    deleteAnnotation,
    errorMessage,
    exportNotes,
    listAnnotations,
    reactionMap,
    startVoiceNoteRecording,
    updateExtract,
    updateMarker,
    updateNote,
  } from "../api";
  import { markerColors, reactionOptions } from "../annotations";
  import { formatDate, t, translate } from "../i18n";
  import { notifySuccess } from "../toast";
  import type {
    AnnotationAnchor,
    AnnotationEntry,
    Note,
    ReactionBucket,
  } from "../types";
  import Icon from "./Icon.svelte";
  import RichNoteEditor from "./RichNoteEditor.svelte";

  type Tab = "marker" | "note" | "extract" | "reaction";
  type Filter = "all" | "bookmark" | Tab;

  interface Props {
    bookId: string;
    bookTitle: string;
    format: "epub" | "pdf";
    sectionCount: number;
    sections: { index: number; title: string }[];
    currentSection: number;
    anchor: AnnotationAnchor;
    open: boolean;
    /** Filtro con el que se abre el panel; sin valor muestra todo. */
    initialTab?: Tab | null;
    refreshToken?: number;
    recordToken?: number;
    /** Al incrementarse abre el editor de notas aunque el panel esté cerrado. */
    composeToken?: number;
    onClose: () => void;
    onComposerClose?: () => void;
    onJump: (section: number, offset: number) => void;
    onRefreshMarkers: () => void | Promise<void>;
    onAddMarker: () => void;
    onError: (message: string) => void;
  }

  let {
    bookId,
    bookTitle,
    format,
    sectionCount,
    sections,
    currentSection,
    anchor,
    open,
    initialTab = null,
    refreshToken = 0,
    recordToken = 0,
    composeToken = 0,
    onClose,
    onComposerClose,
    onJump,
    onRefreshMarkers,
    onAddMarker,
    onError,
  }: Props = $props();

  const UNDO_MS = 6000;

  let entries = $state<AnnotationEntry[]>([]);
  let buckets = $state<ReactionBucket[]>([]);
  let loading = $state(false);
  let localError = $state<string | null>(null);
  let filter = $state<Filter>("all");
  let colorFilter = $state<string | null>(null);
  let sort = $state<"position" | "date">("position");
  let query = $state("");
  let editingId = $state<string | null>(null);
  let editText = $state("");
  let composerOpen = $state(false);
  let editingNote = $state<Note | null>(null);
  let recording = $state(false);
  let recordSeconds = $state(0);
  let recordTimer: ReturnType<typeof setInterval> | undefined;
  /** Borrado diferido: hasta que vence el plazo nada se toca en disco. */
  let removing = $state<AnnotationEntry | null>(null);
  let removeTimer: ReturnType<typeof setTimeout> | undefined;
  let lastRefresh = 0;
  let lastRecord = 0;
  let lastCompose = 0;
  let wasOpen = false;
  let lastBook = "";
  let request = 0;

  let sectionTitles = $derived(
    new Map(sections.map((section) => [section.index, section.title])),
  );
  let live = $derived(
    entries.filter((entry) => entry.data.id !== removing?.data.id),
  );
  let counts = $derived.by(() => {
    const result: Record<Filter, number> = {
      all: live.length,
      marker: 0,
      bookmark: 0,
      note: 0,
      extract: 0,
      reaction: 0,
    };
    for (const entry of live) result[filterOf(entry)] += 1;
    return result;
  });
  let usedColors = $derived(
    markerColors.filter((color) =>
      live.some((entry) => filterOf(entry) === "marker" && colorOf(entry) === color.value),
    ),
  );
  let visible = $derived.by(() => {
    const needle = fold(query.trim());
    const result = live.filter((entry) => {
      if (filter !== "all" && filterOf(entry) !== filter) return false;
      if (colorFilter && colorOf(entry) !== colorFilter) return false;
      return !needle || fold(searchText(entry)).includes(needle);
    });
    return result.sort((left, right) =>
      sort === "date"
        ? right.data.createdAt.localeCompare(left.data.createdAt)
        : (left.data.chapterIndex ?? 0) - (right.data.chapterIndex ?? 0) ||
          (left.data.offsetStart ?? 0) - (right.data.offsetStart ?? 0) ||
          left.data.createdAt.localeCompare(right.data.createdAt),
    );
  });
  let groups = $derived.by(() => {
    if (sort === "date") return [{ key: "all", title: null, items: visible }];
    const result: { key: string; title: string | null; items: AnnotationEntry[] }[] = [];
    for (const entry of visible) {
      const section = entry.data.chapterIndex ?? 0;
      const last = result.at(-1);
      if (last?.key === String(section)) last.items.push(entry);
      else
        result.push({
          key: String(section),
          title: sectionTitle(section),
          items: [entry],
        });
    }
    return result;
  });
  let maxReaction = $derived(Math.max(1, ...buckets.map((bucket) => bucket.total)));
  let heatmap = $derived.by(() => {
    const bySection = new Map(buckets.map((bucket) => [bucket.chapterIndex, bucket]));
    return Array.from({ length: Math.max(0, sectionCount) }, (_, index) => ({
      index,
      bucket: bySection.get(index),
    }));
  });

  $effect(() => {
    const justOpened = open && (!wasOpen || lastBook !== bookId);
    const justClosed = !open && wasOpen;
    wasOpen = open;
    lastBook = bookId;
    if (justOpened) {
      filter = initialTab ?? "all";
      colorFilter = null;
      query = "";
      editingId = null;
      void refresh();
    }
    if (justClosed) {
      closeComposer();
      void commitRemoval();
      if (recording) cancelRecording();
    }
  });

  $effect(() => {
    if (refreshToken !== lastRefresh) {
      lastRefresh = refreshToken;
      if (open) void refresh();
    }
  });

  $effect(() => {
    if (recordToken !== lastRecord) {
      lastRecord = recordToken;
      if (open && !recording) void startRecording();
    }
  });

  $effect(() => {
    if (composeToken !== lastCompose) {
      lastCompose = composeToken;
      localError = null;
      editingNote = null;
      composerOpen = true;
    }
  });

  onDestroy(() => {
    stopRecordTimer();
    if (recording) void cancelVoiceNoteRecording();
    void commitRemoval();
  });

  function fold(value: string): string {
    return value
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLocaleLowerCase();
  }

  function filterOf(entry: AnnotationEntry): Exclude<Filter, "all"> {
    if (entry.type === "marker") {
      return entry.data.kind === "bookmark" ? "bookmark" : "marker";
    }
    return entry.type === "voice_note" ? "note" : entry.type;
  }

  function colorOf(entry: AnnotationEntry): string | null {
    return entry.type === "marker"
      ? (entry.data.color ?? markerColors[0].value)
      : null;
  }

  function searchText(entry: AnnotationEntry): string {
    const { data } = entry;
    const parts: (string | null | undefined)[] = [
      data.text,
      sectionTitle(data.chapterIndex ?? 0),
    ];
    if (entry.type === "marker" || entry.type === "extract") parts.push(entry.data.note);
    if (entry.type === "extract") parts.push(entry.data.citation);
    if (entry.type === "note") parts.push(entry.data.title, entry.data.body);
    if (entry.type === "voice_note") parts.push(entry.data.transcript, entry.data.quote);
    return parts.filter(Boolean).join(" ");
  }

  function fail(cause: unknown) {
    localError = errorMessage(cause);
    onError(localError);
  }

  async function refresh() {
    if (!bookId) return;
    const current = ++request;
    loading = entries.length === 0;
    localError = null;
    try {
      const [list, map] = await Promise.all([
        listAnnotations(bookId, "all"),
        reactionMap(bookId),
      ]);
      if (current !== request) return;
      entries = list;
      buckets = map;
    } catch (cause) {
      if (current === request) fail(cause);
    } finally {
      if (current === request) loading = false;
    }
  }

  function sectionTitle(index: number): string {
    return (
      sectionTitles.get(index) ??
      translate(format === "pdf" ? "annot.page" : "annot.section", {
        number: index + 1,
      })
    );
  }

  function jump(entry: AnnotationEntry) {
    onJump(
      Math.max(0, entry.data.chapterIndex ?? 0),
      Math.max(0, entry.data.offsetStart ?? 0),
    );
    // En el móvil el panel tapa la página: ir al pasaje implica cerrarlo.
    if (window.matchMedia("(max-width: 900px)").matches) onClose();
  }

  function resetFilters() {
    filter = "all";
    colorFilter = null;
    query = "";
  }

  function closeComposer() {
    if (composerOpen) onComposerClose?.();
    composerOpen = false;
    editingNote = null;
  }

  function startEdit(entry: AnnotationEntry) {
    if (entry.type === "note") {
      composerOpen = false;
      editingNote = entry.data;
      return;
    }
    if (entry.type !== "marker" && entry.type !== "extract") return;
    editingId = entry.data.id;
    editText = entry.data.note ?? "";
  }

  async function saveEdit(entry: AnnotationEntry) {
    const note = editText.trim() || null;
    try {
      if (entry.type === "marker") {
        await updateMarker(entry.data.id, colorOf(entry) ?? markerColors[0].value, note);
      } else if (entry.type === "extract") {
        await updateExtract(entry.data.id, note, entry.data.citation);
      }
      editingId = null;
      await Promise.all([refresh(), onRefreshMarkers()]);
    } catch (cause) {
      fail(cause);
    }
  }

  async function changeColor(entry: AnnotationEntry, color: string) {
    if (entry.type !== "marker") return;
    try {
      await updateMarker(entry.data.id, color, entry.data.note);
      await Promise.all([refresh(), onRefreshMarkers()]);
    } catch (cause) {
      fail(cause);
    }
  }

  async function saveNote(payload: {
    title: string | null;
    contentJson: string;
    plainText: string;
  }) {
    try {
      if (editingNote) {
        await updateNote({ noteId: editingNote.id, ...payload });
      } else {
        await addNote({
          bookId,
          chapterIndex: anchor.section,
          offsetStart: anchor.offsetStart,
          offsetEnd: anchor.offsetEnd,
          text: anchor.text.trim() || null,
          ...payload,
        });
      }
      closeComposer();
      notifySuccess(translate("annot.noteSaved"));
      await Promise.all([refresh(), onRefreshMarkers()]);
    } catch (cause) {
      fail(cause);
    }
  }

  async function remove(entry: AnnotationEntry) {
    await commitRemoval();
    removing = entry;
    removeTimer = setTimeout(() => void commitRemoval(), UNDO_MS);
  }

  function undoRemoval() {
    clearTimeout(removeTimer);
    removing = null;
  }

  async function commitRemoval() {
    const entry = removing;
    if (!entry) return;
    clearTimeout(removeTimer);
    try {
      await deleteAnnotation(entry.type, entry.data.id);
      entries = entries.filter((item) => item.data.id !== entry.data.id);
      await onRefreshMarkers();
    } catch (cause) {
      fail(cause);
    } finally {
      if (removing?.data.id === entry.data.id) removing = null;
    }
  }

  async function startRecording() {
    if (recording) return;
    try {
      await startVoiceNoteRecording();
      if (!open) {
        void cancelVoiceNoteRecording();
        return;
      }
      recording = true;
      recordSeconds = 0;
      stopRecordTimer();
      recordTimer = setInterval(() => {
        recordSeconds += 1;
        if (recordSeconds >= 300) void stopRecording();
      }, 1000);
    } catch (cause) {
      fail(cause);
    }
  }

  async function stopRecording() {
    stopRecordTimer();
    try {
      await addVoiceNote({
        bookId,
        chapterIndex: anchor.section,
        offsetStart: anchor.offsetStart,
        offsetEnd: anchor.offsetEnd,
        text: anchor.text.trim() || null,
      });
      await refresh();
    } catch (cause) {
      fail(cause);
      // Si falló antes de detener el micrófono, no lo dejamos abierto.
      void cancelVoiceNoteRecording();
    } finally {
      recording = false;
    }
  }

  function cancelRecording() {
    void cancelVoiceNoteRecording();
    stopRecordTimer();
    recording = false;
  }

  function stopRecordTimer() {
    clearInterval(recordTimer);
    recordTimer = undefined;
  }

  async function exportMarkdown() {
    try {
      const name =
        bookTitle.replace(/[^\p{L}\p{N}]+/gu, "-").slice(0, 60) || "libro";
      const destination = await save({
        defaultPath: `${name}-notas.md`,
        filters: [{ name: "Markdown", extensions: ["md"] }],
      });
      if (!destination) return;
      const result = await exportNotes(bookId, "markdown", destination);
      notifySuccess(
        translate("library.notesExported", {
          count: result.entries,
          path: result.path,
        }),
      );
    } catch (cause) {
      fail(cause);
    }
  }

  function formatDuration(milliseconds: number): string {
    const total = Math.max(0, Math.round(milliseconds / 1000));
    return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
  }

  function excerpt(value: string, length = 260): string {
    const clean = value.replace(/\s+/g, " ").trim();
    return clean.length > length ? `${clean.slice(0, length)}…` : clean;
  }

  function reaction(kind: string) {
    return reactionOptions.find((item) => item.kind === kind);
  }

  function noteDelta(note: Note): string {
    return (
      note.contentJson ?? JSON.stringify({ ops: [{ insert: `${note.body}\n` }] })
    );
  }

  function heatLabel(index: number, bucket: ReactionBucket | undefined): string {
    const detail = bucket
      ? reactionOptions
          .filter((item) => bucket[item.kind] > 0)
          .map((item) => `${item.emoji} ${bucket[item.kind]}`)
          .join(" · ")
      : translate("annot.reactionCount", { count: 0 });
    return `${sectionTitle(index)}: ${detail}`;
  }
</script>

{#snippet chip(id: Filter, label: string)}
  {#if id === "all" || counts[id] > 0 || filter === id}
    <button
      class="chip"
      class:active={filter === id}
      aria-pressed={filter === id}
      onclick={() => {
        filter = id;
        if (id !== "all" && id !== "marker") colorFilter = null;
      }}
    >
      {label} <span class="count">{counts[id]}</span>
    </button>
  {/if}
{/snippet}

{#if open}
  <aside class="annotation-panel" aria-label={$t("annot.title")}>
    <header class="panel-head">
      <div class="panel-heading">
        <span class="panel-mark"><Icon name="bookmark" size={18} /></span>
        <div>
          <h2>{$t("annot.title")}</h2>
          <p>{bookTitle}</p>
        </div>
      </div>
      <span class="head-actions">
        <button
          class="close"
          aria-label={$t("annot.export")}
          title={$t("annot.export")}
          disabled={live.length === 0}
          onclick={exportMarkdown}
        >
          <Icon name="download" size={17} />
        </button>
        <button class="close" aria-label={$t("common.close")} onclick={onClose}>
          <Icon name="close" size={17} />
        </button>
      </span>
    </header>

    {#if entries.length > 0}
      <label class="panel-search">
        <Icon name="search" size={15} />
        <input
          bind:value={query}
          placeholder={$t("annot.search")}
          aria-label={$t("annot.search")}
        />
        {#if query}
          <button
            class="search-clear"
            aria-label={$t("annot.clearSearch")}
            onclick={() => (query = "")}
          >
            <Icon name="close" size={13} />
          </button>
        {/if}
      </label>

      <div class="chips" role="group" aria-label={$t("annot.title")}>
        {@render chip("all", $t("annot.all"))}
        {@render chip("marker", $t("annot.markers"))}
        {@render chip("note", $t("annot.notes"))}
        {@render chip("extract", $t("annot.quotes"))}
        {@render chip("bookmark", $t("annot.bookmarks"))}
        {@render chip("reaction", $t("annot.reactions"))}
      </div>

      <div class="refine">
        {#if usedColors.length > 1 && (filter === "all" || filter === "marker")}
          <div class="color-filter" role="group" aria-label={$t("reader.markerColors")}>
            {#each usedColors as color (color.value)}
              <button
                class="dot"
                class:selected={colorFilter === color.value}
                aria-pressed={colorFilter === color.value}
                aria-label={$t("annot.filterColor", { color: $t(color.name).toLowerCase() })}
                title={$t("annot.filterColor", { color: $t(color.name).toLowerCase() })}
                onclick={() =>
                  (colorFilter = colorFilter === color.value ? null : color.value)}
              >
                <span style:background={color.value}></span>
              </button>
            {/each}
          </div>
        {/if}
        <select bind:value={sort} aria-label={$t("annot.sort")}>
          <option value="position">{$t("annot.byPosition")}</option>
          <option value="date">{$t("annot.byDate")}</option>
        </select>
      </div>
    {/if}

    {#if localError}
      <p class="error" role="alert">{localError}</p>
    {/if}

    <div class="list">
      {#if filter === "reaction" && buckets.length > 0}
        <section class="heatmap-card" aria-label={$t("annot.emotionMap")}>
          <div class="heatmap-head">
            <strong>{$t("annot.emotionMap")}</strong>
            <span class="hint">{$t("annot.reactionCount", { count: counts.reaction })}</span>
          </div>
          <div class="heatmap">
            {#each heatmap as cell (cell.index)}
              <button
                class="cell"
                class:current={cell.index === currentSection}
                style:--heat={(cell.bucket?.total ?? 0) / maxReaction}
                title={heatLabel(cell.index, cell.bucket)}
                aria-label={heatLabel(cell.index, cell.bucket)}
                onclick={() => onJump(cell.index, 0)}
              ></button>
            {/each}
          </div>
        </section>
      {/if}

      {#if loading}
        <p class="hint">{$t("common.loading")}</p>
      {:else if live.length === 0}
        <div class="empty">
          <Icon name="bookmark" size={26} />
          <strong>{$t("annot.empty")}</strong>
          <p>{$t("annot.emptyHelp")}</p>
        </div>
      {:else if visible.length === 0}
        <div class="empty">
          <p>{$t("annot.noMatch")}</p>
          <button class="ghost" onclick={resetFilters}>{$t("annot.resetFilters")}</button>
        </div>
      {/if}

      {#each groups as group (group.key)}
        {#if group.title}<h3>{group.title}</h3>{/if}
        {#each group.items as entry (entry.data.id)}
          {@const marked = entry.type === "marker" && entry.data.kind !== "bookmark"}
          <article
            class="entry"
            class:marked
            style:--mark-color={colorOf(entry) ?? "var(--accent)"}
          >
            <button class="entry-main" onclick={() => jump(entry)} title={$t("annot.goTo")}>
              <span class="meta">
                {#if entry.type === "reaction"}
                  <span aria-hidden="true">{reaction(entry.data.kind)?.emoji}</span>
                  {$t(reaction(entry.data.kind)?.label ?? "notes.typeReaction")}
                {:else if entry.type === "voice_note"}
                  <Icon name="mic" size={13} />
                  {$t(entry.data.audiobookId ? "annot.voiceMark" : "annot.voiceNote")}
                  · {formatDuration(entry.data.durationMs)}
                {:else if entry.type === "note"}
                  <Icon name="edit" size={13} /> {$t("notes.typeNote")}
                {:else if entry.type === "extract"}
                  <Icon name="book" size={13} /> {$t("notes.typeExtract")}
                {:else if !marked}
                  <Icon name="bookmark" size={13} /> {$t("notes.typeMarker")}
                {/if}
                <time>{formatDate(entry.data.createdAt, { day: "2-digit", month: "short" })}</time>
                {#if sort === "date"}
                  <span>· {sectionTitle(entry.data.chapterIndex ?? 0)}</span>
                {/if}
              </span>
              {#if entry.type === "note"}
                {#if entry.data.title}<strong>{entry.data.title}</strong>{/if}
                <span class="body">{excerpt(entry.data.body)}</span>
              {/if}
              {#if entry.data.text}
                <span class="quote">{excerpt(entry.data.text)}</span>
              {/if}
              {#if entry.type === "voice_note" && entry.data.transcript}
                <span class="body">{excerpt(entry.data.transcript)}</span>
              {/if}
              {#if (entry.type === "marker" || entry.type === "extract") && entry.data.note && editingId !== entry.data.id}
                <span class="body">{entry.data.note}</span>
              {/if}
            </button>

            {#if entry.type === "voice_note"}
              {#if entry.data.audioPath}
                <!-- El archivo vive en assets/notes_audio y se sirve por el protocolo asset. -->
                <audio controls preload="none" src={convertFileSrc(entry.data.audioPath)}></audio>
              {:else}
                <span class="error">{$t("annot.missingAudio")}</span>
              {/if}
            {/if}

            {#if editingId === entry.data.id}
              <div class="editor">
                {#if marked}
                  <div class="palette" role="group" aria-label={$t("reader.markerColors")}>
                    {#each markerColors as color (color.value)}
                      <button
                        class="dot"
                        class:selected={colorOf(entry) === color.value}
                        aria-label={$t(color.name)}
                        title={$t(color.name)}
                        onclick={() => changeColor(entry, color.value)}
                      >
                        <span style:background={color.value}></span>
                      </button>
                    {/each}
                  </div>
                {/if}
                <textarea
                  bind:value={editText}
                  rows="3"
                  placeholder={$t("annot.notePlaceholder")}
                  aria-label={$t("annot.editNote")}
                  onkeydown={(event) => {
                    event.stopPropagation();
                    if (event.key === "Escape") editingId = null;
                    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
                      void saveEdit(entry);
                    }
                  }}
                ></textarea>
                <div class="editor-actions">
                  <button class="ghost" onclick={() => (editingId = null)}>
                    {$t("common.cancel")}
                  </button>
                  <button class="primary" onclick={() => saveEdit(entry)}>
                    {$t("common.save")}
                  </button>
                </div>
              </div>
            {:else}
              <div class="entry-actions">
                {#if entry.type === "marker" || entry.type === "extract" || entry.type === "note"}
                  <button onclick={() => startEdit(entry)}>
                    <Icon name="edit" size={14} />
                    {entry.type !== "note" && !entry.data.note
                      ? $t("annot.addNote")
                      : $t("common.edit")}
                  </button>
                {/if}
                <button class="delete" onclick={() => remove(entry)}>
                  <Icon name="trash" size={14} />
                  {$t("common.delete")}
                </button>
              </div>
            {/if}
          </article>
        {/each}
      {/each}
    </div>

    {#if removing}
      <div class="undo" role="status">
        <span>{$t("annot.deleted")}</span>
        <button onclick={undoRemoval}>{$t("common.undo")}</button>
      </div>
    {/if}

    <footer class="panel-cta">
      {#if recording}
        <p class="recording" role="status">
          {$t("annot.recordingFor", { section: sectionTitle(anchor.section) })}
        </p>
        <button class="ghost" onclick={cancelRecording}>{$t("common.cancel")}</button>
        <button class="primary" onclick={stopRecording}>
          {$t("annot.stopRecording", { time: formatDuration(recordSeconds * 1000) })}
        </button>
      {:else}
        <button
          class="primary"
          onclick={() => {
            editingNote = null;
            composerOpen = true;
          }}
        >
          <Icon name="edit" size={16} /> {$t("annot.newNote")}
        </button>
        <button
          class="ghost"
          onclick={startRecording}
          aria-label={$t("annot.recordVoice")}
          title={$t("annot.recordVoice")}
        >
          <Icon name="mic" size={17} />
        </button>
        <button
          class="ghost"
          onclick={onAddMarker}
          aria-label={$t("annot.addBookmark")}
          title={$t("annot.addBookmark")}
        >
          <Icon name="bookmark" size={17} />
        </button>
      {/if}
    </footer>
  </aside>
{/if}

{#if composerOpen || editingNote}
  <div class="modal-backdrop" role="presentation" onclick={closeComposer}>
    <div
      class="modal"
      role="dialog"
      aria-modal="true"
      tabindex="-1"
      aria-label={editingNote ? $t("annot.editNote") : $t("annot.newNote")}
      onclick={(event) => event.stopPropagation()}
      onkeydown={(event) => {
        event.stopPropagation();
        if (event.key === "Escape") closeComposer();
      }}
    >
      <header class="note-head">
        <div class="panel-heading">
          <span class="panel-mark"><Icon name="edit" size={18} /></span>
          <div>
            <h2>{editingNote ? $t("annot.editNote") : $t("annot.newNote")}</h2>
            <p>{sectionTitle(editingNote?.chapterIndex ?? anchor.section)}</p>
          </div>
        </div>
        <button class="close" aria-label={$t("common.close")} onclick={closeComposer}>
          <Icon name="close" size={17} />
        </button>
      </header>
      {#if localError}
        <p class="error" role="alert">{localError}</p>
      {/if}
      {#if editingNote ? editingNote.text : anchor.text}
        <div class="quote-card">
          <span class="quote-label">{$t("annot.selectedText")}</span>
          <blockquote>{excerpt((editingNote ? editingNote.text : anchor.text) ?? "")}</blockquote>
        </div>
      {/if}
      {#key editingNote?.id ?? "new-note"}
        <RichNoteEditor
          initialJson={editingNote ? noteDelta(editingNote) : null}
          initialTitle={editingNote?.title ?? null}
          onSave={saveNote}
          onCancel={closeComposer}
        />
      {/key}
    </div>
  </div>
{/if}

<style>
  .annotation-panel {
    position: fixed;
    z-index: 70;
    top: 4.75rem;
    right: 1rem;
    bottom: 1rem;
    display: flex;
    flex-direction: column;
    width: min(27rem, calc(100vw - 2rem));
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: 22px;
    background: var(--surface);
    box-shadow: var(--shadow-lg);
  }

  button {
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: 0.78rem;
    cursor: pointer;
  }

  button:disabled {
    opacity: 0.45;
    cursor: default;
  }

  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .primary {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--accent-contrast);
    font-weight: 600;
  }

  .ghost {
    background: var(--surface-2);
    color: var(--muted);
  }

  .panel-head,
  .note-head {
    display: flex;
    flex: 0 0 auto;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 16px 10px;
  }

  .panel-heading {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .panel-heading > div {
    min-width: 0;
  }

  .panel-mark {
    display: grid;
    flex: 0 0 auto;
    place-items: center;
    width: 38px;
    height: 38px;
    border: 1px solid var(--accent-line);
    border-radius: 12px;
    background: var(--accent-soft);
    color: var(--accent);
  }

  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 1.05rem;
    font-weight: 600;
  }

  .panel-heading p {
    margin: 2px 0 0;
    overflow: hidden;
    color: var(--muted);
    font-size: 0.7rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .head-actions {
    display: flex;
    gap: 2px;
  }

  .close {
    display: grid;
    flex: 0 0 auto;
    place-items: center;
    width: 38px;
    height: 38px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: var(--muted);
  }

  .close:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
  }

  .panel-search {
    display: flex;
    flex: 0 0 auto;
    align-items: center;
    gap: 6px;
    margin: 0 14px 8px;
    padding: 3px 4px 3px 10px;
    border: 1px solid var(--border);
    border-radius: 13px;
    background: var(--surface-2);
    color: var(--muted);
  }

  .panel-search:focus-within {
    border-color: var(--accent-line);
    background: var(--surface);
  }

  .panel-search input:not([type="checkbox"]):not([type="radio"]):not([type="range"]) {
    flex: 1;
    min-width: 0;
    min-height: 32px;
    padding: 0;
    border: 0;
    outline: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 0.8rem;
  }

  .search-clear {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: var(--surface-3);
    color: var(--muted);
  }

  .chips {
    display: flex;
    flex: 0 0 auto;
    gap: 5px;
    padding: 0 14px 8px;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .chip {
    display: flex;
    flex: none;
    align-items: center;
    gap: 5px;
    min-height: 32px;
    padding: 0 11px;
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--muted);
    font-size: 0.72rem;
    font-weight: 600;
  }

  .chip.active {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--accent-contrast);
  }

  .count {
    opacity: 0.75;
    font-variant-numeric: tabular-nums;
  }

  .refine {
    display: flex;
    flex: 0 0 auto;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 0 14px 8px;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 55%, transparent);
  }

  .refine select {
    min-height: 30px;
    margin-left: auto;
    padding: 0 6px;
    border: 0;
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: 0.72rem;
  }

  .color-filter,
  .palette {
    display: flex;
    flex-wrap: wrap;
    margin-left: -6px;
  }

  .dot {
    display: grid;
    place-items: center;
    width: 30px;
    min-width: 30px;
    height: 30px;
    min-height: 30px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: transparent;
  }

  .dot span {
    width: 18px;
    height: 18px;
    border: 1px solid color-mix(in srgb, #000 22%, transparent);
    border-radius: 50%;
  }

  .dot.selected span {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .list {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
    padding: 10px 14px 16px;
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  .list > * {
    flex: 0 0 auto;
  }

  h3 {
    margin: 8px 2px 0;
    color: var(--muted);
    font-family: var(--font-sans);
    font-size: 0.72rem;
    font-weight: 650;
  }

  .entry {
    padding: 10px 12px 6px;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: var(--surface);
  }

  .entry.marked {
    box-shadow: inset 4px 0 0 var(--mark-color);
    padding-left: 16px;
  }

  .entry:hover {
    border-color: var(--accent-line);
  }

  .entry-main {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 4px;
    width: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    text-align: left;
    font-weight: 400;
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
    color: var(--muted);
    font-size: 0.68rem;
  }

  .quote {
    font-family: var(--font-reading);
    font-size: 0.88rem;
    font-style: italic;
    line-height: 1.5;
  }

  .body {
    font-size: 0.8rem;
    line-height: 1.5;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .entry-actions {
    display: flex;
    justify-content: flex-end;
    gap: 2px;
    margin-top: 2px;
  }

  .entry-actions button {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-height: 34px;
    padding: 0 9px;
    border: 0;
    background: transparent;
    color: var(--muted);
    font-size: 0.72rem;
  }

  .entry-actions button:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .entry-actions .delete:hover {
    color: var(--warn);
  }

  .entry .error {
    margin: 4px 0 0;
  }

  .editor {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 8px 0 6px;
  }

  .editor textarea {
    width: 100%;
    padding: 9px 11px;
    border: 1px solid var(--border);
    border-radius: 11px;
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: 0.82rem;
    line-height: 1.5;
    resize: vertical;
  }

  .editor-actions {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }

  .editor-actions button {
    min-height: 36px;
    padding: 0 14px;
  }

  .undo {
    display: flex;
    flex: 0 0 auto;
    align-items: center;
    justify-content: space-between;
    margin: 0 14px 10px;
    padding: 4px 4px 4px 14px;
    border-radius: 12px;
    background: var(--text);
    color: var(--surface);
    font-size: 0.78rem;
  }

  .undo button {
    min-height: 36px;
    padding: 0 12px;
    border: 0;
    background: transparent;
    color: inherit;
    font-weight: 700;
    text-decoration: underline;
  }

  .hint {
    margin: 0;
    color: var(--muted);
    font-size: 0.74rem;
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    margin: auto;
    padding: 24px 18px;
    color: var(--muted);
    font-size: 0.8rem;
    text-align: center;
  }

  .empty strong {
    color: var(--text);
    font-size: 0.92rem;
  }

  .empty p {
    max-width: 18rem;
    margin: 0;
    line-height: 1.5;
  }

  .empty button {
    min-height: 36px;
    padding: 0 14px;
  }

  .heatmap-card {
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: var(--surface-2);
  }

  .heatmap-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: 8px;
    font-size: 0.8rem;
  }

  .heatmap {
    display: flex;
    gap: 2px;
    overflow-x: auto;
  }

  .cell {
    flex: 1 0 8px;
    min-width: 8px;
    height: 30px;
    min-height: 0;
    padding: 0;
    border-radius: 4px;
    background: color-mix(
      in srgb,
      var(--accent) calc(8% + var(--heat) * 80%),
      var(--surface)
    );
  }

  .cell.current {
    border: 2px solid var(--text);
  }

  .error {
    margin: 0 14px 8px;
    color: var(--warn);
    font-size: 0.78rem;
  }

  audio {
    width: 100%;
    height: 2.2rem;
    margin-top: 6px;
  }

  .panel-cta {
    display: flex;
    flex: 0 0 auto;
    flex-wrap: wrap;
    gap: 8px;
    padding: 10px 14px calc(10px + var(--safe-bottom));
    border-top: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
    background: color-mix(in srgb, var(--surface-2) 70%, var(--surface));
  }

  .panel-cta button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    min-width: 46px;
    min-height: 44px;
    border-radius: 12px;
  }

  .panel-cta .primary {
    flex: 1;
  }

  .recording {
    flex: 1 0 100%;
    margin: 0;
    color: var(--warn);
    font-size: 0.78rem;
  }

  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 90;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 1.2rem;
    background: color-mix(in srgb, #000 45%, transparent);
  }

  .modal {
    width: min(34rem, 100%);
    max-height: 90vh;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: 22px;
    background: var(--surface);
    box-shadow: var(--shadow-lg);
  }

  .note-head {
    position: sticky;
    top: 0;
    z-index: 2;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
    background: var(--surface);
  }

  .quote-card {
    margin: 12px 16px 4px;
    padding: 10px 12px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--accent) 7%, var(--surface));
  }

  .quote-label {
    display: block;
    margin-bottom: 4px;
    color: var(--accent);
    font-size: 0.68rem;
    font-weight: 650;
  }

  .quote-card blockquote {
    margin: 0;
    font-family: var(--font-reading);
    font-size: 0.88rem;
    font-style: italic;
    line-height: 1.5;
  }

  .modal :global(.rich-note) {
    padding: 10px 16px 16px;
  }

  @media (max-width: 900px) {
    .annotation-panel {
      top: auto;
      right: 0;
      bottom: 0;
      left: 0;
      width: 100%;
      height: min(86dvh, 52rem);
      border-width: 1px 0 0;
      border-radius: 22px 22px 0 0;
    }

    .close {
      width: 44px;
      height: 44px;
    }

    .chip {
      min-height: 38px;
      font-size: 0.78rem;
    }

    .dot {
      width: 40px;
      height: 40px;
    }

    .entry-actions button,
    .editor-actions button,
    .undo button {
      min-height: 44px;
    }

    .modal-backdrop {
      align-items: flex-end;
      padding: 0;
    }

    .modal {
      width: 100%;
      max-height: 92dvh;
      border-width: 1px 0 0;
      border-radius: 22px 22px 0 0;
      padding-bottom: var(--safe-bottom);
    }
  }

  .chips::-webkit-scrollbar {
    display: none;
  }
</style>
