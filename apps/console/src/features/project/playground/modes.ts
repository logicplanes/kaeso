import type { DecisionQuestion, ImageParameterOptions, ParameterPanelProps, PlaygroundParameters, ReasoningEffort } from "@logicplanes/kaeso-ui/playground";
import type { PlaygroundModel } from "~/api/queries/playground";
import { EFFORTS } from "~/format/playground-search";
import { t } from "~/i18n";
import { DECISION_IMAGES, filesFor, type TurnFile } from "./attachments";
import { asks, decisionRun } from "./decisions";
import { mediaRun, type MediaContext } from "./media";
import { requestFor, takesEffort } from "./request";
import type { Mode, Turn } from "./responses";
import type { Sent } from "./use-threads";

const MODE_LABELS: Record<Exclude<Mode, "text">, () => string> = {
  image: () => t("playground.mode.image", "Images"),
  speech: () => t("playground.mode.speech", "Speech"),
  sound_effects: () => t("playground.mode.soundEffects", "Sound effects"),
  music: () => t("playground.mode.music", "Music"),
  transcription: () => t("playground.mode.transcription", "Transcription"),
  video: () => t("playground.mode.video", "Video"),
  decision: () => t("playground.mode.decision", "Decisions"),
};

export const modeLabel = (mode: Exclude<Mode, "text">): string => MODE_LABELS[mode]();

/** What one column sends for a prompt: the questions to a model that answers them, otherwise the prompt in its model's mode. */
export function sendFor(
  ctx: MediaContext,
  m: PlaygroundModel,
  turns: readonly Turn[],
  prompt: string,
  files: readonly TurnFile[],
  p: PlaygroundParameters,
  questions: readonly DecisionQuestion[],
): Sent {
  if (asks(m, questions)) {
    const images = m.decisions?.images ? files.filter((f) => DECISION_IMAGES.includes(f.type)) : [];
    return { mode: "decision", files: images, questions: [...questions], media: decisionRun(ctx, m, questions, prompt, images) };
  }
  const taken = filesFor(m, files);
  return m.mode === "text"
    ? { mode: "text", files: taken, request: requestFor(m, turns, prompt, p, taken) }
    : { mode: m.mode, files: taken, media: mediaRun(ctx, m, prompt, taken, p) };
}

type PanelOptions = Pick<ParameterPanelProps, "instructions" | "sampling" | "reasoning" | "text" | "image" | "voices" | "duration" | "translate">;

/** The parameters the chosen models take, each section only for the modes they cover. */
export function panelOptions(chosen: readonly PlaygroundModel[]): PanelOptions {
  const texts = chosen.filter((m) => m.mode === "text");
  const images = chosen.flatMap((m) => (m.mode === "image" && m.image ? [m.image] : []));
  const speakers = chosen.filter((m) => m.mode === "speech");
  const reasoners = texts.filter((m) => m.reasoning);
  const takers = reasoners.filter(takesEffort);
  const efforts: ReasoningEffort[] | boolean = reasoners.length
    ? takers.some((m) => m.efforts.length === 0)
      ? true
      : EFFORTS.filter((e) => takers.some((m) => m.efforts.includes(e)))
    : false;
  const image: ImageParameterOptions | undefined = images.length
    ? {
        maxCount: Math.max(...images.map((o) => o.max_count)),
        qualities: [...new Set(images.flatMap((o) => o.qualities))],
        sizes: images.some((o) => o.size === "pixels"),
      }
    : undefined;
  const voices = speakers.length ? (speakers.every((m) => m.voices.length) ? [...new Set(speakers.flatMap((m) => m.voices))] : true) : false;
  const text = chosen.length === 0 || texts.length > 0;
  return {
    text,
    instructions: text,
    sampling: chosen.length === 0 || texts.some((m) => m.temperature),
    reasoning: efforts,
    ...(image ? { image } : {}),
    voices,
    duration: chosen.some((m) => (m.mode === "sound_effects" || m.mode === "music") && m.durations),
    translate: chosen.some((m) => m.mode === "transcription" && m.translations),
  };
}

/** How many images an image model makes for the parameters, so its column holds room for them. */
export const imagesExpected = (m: PlaygroundModel | null, p: PlaygroundParameters) =>
  m?.mode === "image" ? Math.max(1, Math.min(p.imageCount ?? 1, m.image?.max_count ?? 1)) : 1;
