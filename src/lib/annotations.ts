import type { MessageKey } from "./i18n";
import type { ReactionKind } from "./types";

/// Colores de resaltado. Los valores no cambian: son los que ya guardan las
/// anotaciones existentes y los que viajan al sincronizar.
export const markerColors: { value: string; name: MessageKey }[] = [
  { value: "#ffd166", name: "color.yellow" },
  { value: "#8ecae6", name: "color.blue" },
  { value: "#b7e4c7", name: "color.mint" },
  { value: "#ffb4a2", name: "color.coral" },
  { value: "#cdb4db", name: "color.lilac" },
  { value: "#f4a261", name: "color.orange" },
  { value: "#90be6d", name: "color.green" },
  { value: "#e9c46a", name: "color.gold" },
];

export const reactionOptions: {
  kind: ReactionKind;
  emoji: string;
  label: MessageKey;
}[] = [
  { kind: "like", emoji: "👍", label: "notes.reactionLike" },
  { kind: "surprise", emoji: "😮", label: "notes.reactionSurprise" },
  { kind: "tension", emoji: "😬", label: "notes.reactionTension" },
  { kind: "boredom", emoji: "😴", label: "notes.reactionBoredom" },
  { kind: "emotion", emoji: "🥹", label: "notes.reactionEmotion" },
];

const COLOR_KEY = "kora.reader.markerColor";

/// Último color usado, para no volver siempre al amarillo.
export function lastMarkerColor(): string {
  const saved = localStorage.getItem(COLOR_KEY);
  return markerColors.some((color) => color.value === saved)
    ? saved!
    : markerColors[0].value;
}

export function rememberMarkerColor(color: string) {
  localStorage.setItem(COLOR_KEY, color);
}
