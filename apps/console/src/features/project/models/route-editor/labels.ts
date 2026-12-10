import type { RouteClassifyReads, RouteFailure, RouteFeature, RouteRule, RouteUnclassified } from "~/api/generated/types";
import { formatDuration, formatNumber } from "@logicplanes/kaeso-ui/format";
import { dialectLabel } from "~/format/labels";
import { locale, t } from "~/i18n";
import type { BestBy, DraftBest, DraftClassify, DraftCondition, DraftSplit, Move, Problem, Template } from "./draft";

export const kindLabel = {
  start: () => t("models.route.kind.start", "Start"),
  model: () => t("models.route.kind.model", "Model"),
  condition: () => t("models.route.kind.condition", "Condition"),
  split: () => t("models.route.kind.split", "Split"),
  best: () => t("models.route.kind.best", "Best"),
  classify: () => t("models.route.kind.classify", "Classify"),
};

export const readsLabel: Record<RouteClassifyReads, () => string> = {
  last_message: () => t("models.route.classify.reads.last", "The last message"),
  first_message: () => t("models.route.classify.reads.first", "The first message"),
  all_messages: () => t("models.route.classify.reads.all", "Every message"),
};

export const readsHint: Record<RouteClassifyReads, () => string> = {
  last_message: () => t("models.route.classify.readsHint.last", "What the user asks now; best for chats and agents."),
  first_message: () => t("models.route.classify.readsHint.first", "The task the conversation started with; a request keeps its label."),
  all_messages: () => t("models.route.classify.readsHint.all", "Everything the user wrote, its start and end kept when it's long."),
};

export const unclassifiedLabel: Record<RouteUnclassified, () => string> = {
  unsure: () => t("models.route.classify.why.unsure", "The model wasn't sure enough"),
  refused: () => t("models.route.classify.why.refused", "The model refused to answer"),
  timeout: () => t("models.route.classify.why.timeout", "No label in time"),
  failed: () => t("models.route.classify.why.failed", "The decision model failed"),
  limited: () => t("models.route.classify.why.limited", "A limit held the decision model back"),
  held: () => t("models.route.classify.why.held", "The decision model is resting after a failure"),
  skipped: () => t("models.route.classify.why.skipped", "The caller can't use the decision model"),
  no_text: () => t("models.route.classify.why.noText", "The request has no text of the user's"),
  token_count: () => t("models.route.classify.why.tokenCount", "A token count asks no decision model"),
  removed: () => t("models.route.classify.why.removed", "The decision model was removed"),
};

export function classifyTitle(step: DraftClassify): string {
  const labels = step.branches.map((b) => b.label.trim()).filter(Boolean);
  return labels.length ? orList(labels) : t("models.route.classify.noLabels", "No labels yet");
}

export function classifySubtitle(step: DraftClassify): string {
  return t("models.route.classify.labels", "{count, plural, one {# label} other {# labels}} and Else", { count: step.branches.length });
}

export const byLabel: Record<BestBy, () => string> = {
  cost: () => t("models.route.best.cost", "Lowest cost"),
  latency: () => t("models.route.best.latency", "Lowest latency"),
  throughput: () => t("models.route.best.throughput", "Most tokens per second"),
  least_busy: () => t("models.route.best.leastBusy", "Least busy"),
};

export const byHint: Record<BestBy, () => string> = {
  cost: () => t("models.route.bestHint.cost", "The branch whose model costs least for the request, at its prices and the usual output."),
  latency: () => t("models.route.bestHint.latency", "The branch whose model answered soonest lately: its first token when streamed, else its reply."),
  throughput: () => t("models.route.bestHint.throughput", "The branch whose model wrote the most output tokens per second over the last ten minutes."),
  least_busy: () => t("models.route.bestHint.leastBusy", "The branch whose model has the fewest requests in flight on this gateway."),
};

const NANO_USD = 1_000_000_000;
const PER_THOUSAND = 1000;
const COST_DIGITS = 6;

export function bestValue(by: BestBy, value: number | null | undefined): string {
  if (typeof value !== "number") return t("models.route.best.noNumber", "No number yet");
  switch (by) {
    case "cost":
      return new Intl.NumberFormat(locale(), { style: "currency", currency: "USD", maximumFractionDigits: COST_DIGITS }).format(value / NANO_USD);
    case "latency":
      return formatDuration(value);
    case "throughput":
      return t("models.route.best.tokensPerSecond", "{count} tokens/s", { count: formatNumber(Math.round(value / PER_THOUSAND)) });
    case "least_busy":
      return t("models.route.best.inFlight", "{count} in flight", { count: formatNumber(value) });
  }
}

export function bestNumber(by: BestBy, branch: { value?: number | null; samples?: number | null }): string {
  const value = bestValue(by, branch.value);
  return typeof branch.samples !== "number" || typeof branch.value !== "number"
    ? value
    : t("models.route.best.withSamples", "{value} over {count, plural, one {# request} other {# requests}}", { value, count: branch.samples });
}

export const bestTitle = (step: DraftBest) => byLabel[step.by]();

export const failureLabel: Record<RouteFailure, () => string> = {
  unavailable: () => t("models.route.failure.unavailable", "The provider is unavailable"),
  limited: () => t("models.route.failure.limited", "A rate limit or budget is reached"),
  unsupported: () => t("models.route.failure.unsupported", "The model can't take the request"),
  rejected: () => t("models.route.failure.rejected", "The provider refuses the request"),
};

export const failureHint: Record<RouteFailure, () => string> = {
  unavailable: () => t("models.route.failureHint.unavailable", "Unreachable, overloaded, 5xx, a timeout or a refused provider key."),
  limited: () => t("models.route.failureHint.limited", "The provider's 429, or a Kaeso limit or budget for this model."),
  unsupported: () => t("models.route.failureHint.unsupported", "It lacks images, PDFs, tools or another feature the request uses."),
  rejected: () => t("models.route.failureHint.rejected", "A 400 such as a context that is too long; only for a better fallback."),
};

export const featureLabel: Record<RouteFeature, () => string> = {
  images: () => t("models.route.feature.images", "Images"),
  pdfs: () => t("models.route.feature.pdfs", "PDFs"),
  tools: () => t("models.route.feature.tools", "Tools"),
  reasoning: () => t("models.route.feature.reasoning", "Reasoning"),
  structured_output: () => t("models.route.feature.structuredOutput", "A JSON schema"),
  streaming: () => t("models.route.feature.streaming", "Streaming"),
};

export const fieldLabel: Record<RouteRule["field"], () => string> = {
  header: () => t("models.route.field.header", "Header"),
  format: () => t("models.route.field.format", "API format"),
  feature: () => t("models.route.field.feature", "Feature"),
  input_tokens: () => t("models.route.field.inputTokens", "Input tokens"),
  key: () => t("models.route.field.key", "API key"),
  member: () => t("models.route.field.member", "Member"),
  service_account: () => t("models.route.field.serviceAccount", "Service account"),
};

export type Names = { key: (id: string) => string; member: (id: string) => string; serviceAccount: (id: string) => string };

const LATIN = /[A-Za-z0-9]/;
const HAN_WORD = /^[\u4e00-\u9fff]+$/;

// Chinese text sets a space between a Chinese word and Latin text, which Intl.ListFormat leaves
// out: "simple 或 complex", while "、" never takes one.
function spacedOr(items: string[]): string {
  const parts = new Intl.ListFormat(locale(), { type: "disjunction" }).formatToParts(items);
  if (!locale().startsWith("zh")) return parts.map((p) => p.value).join("");
  return parts
    .map((p, i) => {
      if (p.type !== "literal" || !HAN_WORD.test(p.value)) return p.value;
      const before = LATIN.test(parts[i - 1]?.value.at(-1) ?? "") ? " " : "";
      const after = LATIN.test(parts[i + 1]?.value.at(0) ?? "") ? " " : "";
      return `${before}${p.value}${after}`;
    })
    .join("");
}

export const orList = (items: string[]) =>
  items.length <= 3
    ? spacedOr(items)
    : t("models.route.listMore", "{first} or {count} others", { first: items.slice(0, 1).join(""), count: formatNumber(items.length - 1) });

function headerSummary(rule: Extract<RouteRule, { field: "header" }>): string {
  const name = rule.name.trim() || t("models.route.unnamedHeader", "A header");
  const value = rule.value ?? "";
  switch (rule.op) {
    case "equals":
      return t("models.route.rule.equals", "{name} is {value}", { name, value });
    case "not_equals":
      return t("models.route.rule.notEquals", "{name} isn't {value}", { name, value });
    case "contains":
      return t("models.route.rule.contains", "{name} contains {value}", { name, value });
    case "present":
      return t("models.route.rule.present", "{name} is sent", { name });
    case "absent":
      return t("models.route.rule.absent", "{name} isn't sent", { name });
  }
}

export function ruleSummary(rule: RouteRule, names: Names): string {
  switch (rule.field) {
    case "header":
      return headerSummary(rule);
    case "format": {
      const formats = orList(rule.value.map(dialectLabel));
      return rule.op === "in"
        ? t("models.route.rule.formatIn", "Sent as {formats}", { formats })
        : t("models.route.rule.formatNotIn", "Not sent as {formats}", { formats });
    }
    case "feature": {
      const feature = featureLabel[rule.value]();
      return rule.op === "used"
        ? t("models.route.rule.uses", "Uses {feature}", { feature })
        : t("models.route.rule.doesntUse", "Doesn't use {feature}", { feature });
    }
    case "input_tokens": {
      const count = formatNumber(rule.value);
      return rule.op === "at_least"
        ? t("models.route.rule.atLeast", "{count} input tokens or more", { count })
        : t("models.route.rule.below", "Under {count} input tokens", { count });
    }
    case "key": {
      const who = orList(rule.value.map(names.key));
      return rule.op === "in" ? t("models.route.rule.keyIn", "Sent with {who}", { who }) : t("models.route.rule.keyNotIn", "Not sent with {who}", { who });
    }
    case "member": {
      const who = orList(rule.value.map(names.member));
      return rule.op === "in" ? t("models.route.rule.memberIn", "Sent by {who}", { who }) : t("models.route.rule.memberNotIn", "Not sent by {who}", { who });
    }
    case "service_account": {
      const who = orList(rule.value.map(names.serviceAccount));
      return rule.op === "in" ? t("models.route.rule.accountIn", "Sent by {who}", { who }) : t("models.route.rule.accountNotIn", "Not sent by {who}", { who });
    }
  }
}

export function conditionTitle(step: DraftCondition, names: Names): string {
  const [first] = step.rules;
  return first ? ruleSummary(first, names) : t("models.route.noRules", "No rules yet");
}

export function conditionSubtitle(step: DraftCondition): string {
  const count = step.rules.length;
  if (count === 1) return t("models.route.oneRule", "1 rule");
  return step.match === "all"
    ? t("models.route.allRules", "All of {count} rules", { count: formatNumber(count) })
    : t("models.route.anyRule", "Any of {count} rules", { count: formatNumber(count) });
}

export function splitTitle(step: DraftSplit): string {
  switch (step.by) {
    case "caller":
      return t("models.route.byCaller", "By caller");
    case "header": {
      const header = step.header.trim();
      return header ? t("models.route.byHeaderName", "By {header}", { header }) : t("models.route.byHeader", "By header");
    }
    case "request":
      return t("models.route.byRequest", "Per request");
  }
}

export function splitSubtitle(step: DraftSplit | DraftBest): string {
  return t("models.route.branches", "{count} branches", { count: formatNumber(step.branches.length) });
}

export function weightLabel(weight: number): string {
  return t("models.route.weight", "{weight}%", { weight: formatNumber(weight) });
}

export function problemLabel(p: Problem): string {
  switch (p.kind) {
    case "noModel":
      return t("models.route.problem.noModel", "Choose a model");
    case "removedModel":
      return t("models.route.problem.removedModel", "Model removed");
    case "weights":
      return t("models.route.problem.weights", "Weights add up to {total}%", { total: formatNumber(p.total) });
    case "headerName":
      return t("models.route.problem.headerName", "Name the header");
    case "secretHeader":
      return t("models.route.problem.secretHeader", "Header carries credentials");
    case "headerValue":
      return t("models.route.problem.headerValue", "Give the header's value");
    case "noFormats":
      return t("models.route.problem.noFormats", "Choose a format");
    case "tokens":
      return t("models.route.problem.tokens", "Give a token count");
    case "noIds":
      return t("models.route.problem.noIds", "Choose at least one");
    case "timeout":
      return t("models.route.problem.timeout", "Timeout out of range");
    case "fallBackOn":
      return t("models.route.problem.fallBackOn", "Choose when it falls back");
    case "tooMany":
      return t("models.route.problem.tooMany", "Over 32 steps");
    case "tooDeep":
      return t("models.route.problem.tooDeep", "Over 12 steps deep");
    case "noDecisions":
      return t("models.route.problem.noDecisions", "Choose a decision model");
    case "question":
      return t("models.route.problem.question", "Question over 500 characters");
    case "labels":
      return t("models.route.problem.labels", "Give 2 to 8 labels");
    case "labelName":
      return t("models.route.problem.labelName", "Name each label");
    case "labelTaken":
      return t("models.route.problem.labelTaken", "Labels must differ");
    case "labelDescription":
      return t("models.route.problem.labelDescription", "Describe each label");
    case "minProbability":
      return t("models.route.problem.minProbability", "Probability out of range");
    case "classifyTimeout":
      return t("models.route.problem.classifyTimeout", "Wait out of range");
    case "classifyTokens":
      return t("models.route.problem.classifyTokens", "Text length out of range");
    case "classifyAfterModel":
      return t("models.route.problem.classifyAfterModel", "Move it before every model");
    case "classifyMany":
      return t("models.route.problem.classifyMany", "Over 4 classify steps");
    case "classifyNested":
      return t("models.route.problem.classifyNested", "Nested too deeply");
  }
}

export const templateLabel: Record<Template, () => string> = {
  single: () => t("models.route.template.single", "One model"),
  chain: () => t("models.route.template.chain", "A fallback chain"),
  header: () => t("models.route.template.header", "By a header"),
  long: () => t("models.route.template.long", "Long prompts elsewhere"),
  ab: () => t("models.route.template.ab", "An A/B test"),
  cheapest: () => t("models.route.template.cheapest", "The cheapest model"),
  fastest: () => t("models.route.template.fastest", "The fastest model"),
  difficulty: () => t("models.route.template.difficulty", "By difficulty"),
  task: () => t("models.route.template.task", "By task"),
};

export const templateHint: Record<Template, () => string> = {
  single: () => t("models.route.templateHint.single", "Every request goes to one model."),
  chain: () => t("models.route.templateHint.chain", "Tries a model, then the next one when it fails."),
  header: () => t("models.route.templateHint.header", "Requests with x-plan: enterprise get their own models."),
  long: () => t("models.route.templateHint.long", "Requests of 100,000 input tokens or more go to another model."),
  ab: () => t("models.route.templateHint.ab", "Callers split 50/50 between two models, each staying on one."),
  cheapest: () => t("models.route.templateHint.cheapest", "Each request goes to the model that costs least for it."),
  fastest: () => t("models.route.templateHint.fastest", "Each request goes to the model that answers fastest right now."),
  difficulty: () => t("models.route.templateHint.difficulty", "A decision model sends simple requests to a small model, the rest to a strong one."),
  task: () => t("models.route.templateHint.task", "A decision model sends code and writing to models of their own."),
};

export const templateLabels = {
  simple: () => t("models.route.template.simpleLabel", "Short questions, small edits and lookups that a small model answers well."),
  complex: () => t("models.route.template.complexLabel", "Reasoning over several steps, code across files, analysis or long writing."),
  code: () => t("models.route.template.codeLabel", "Writing, reviewing or fixing code, and questions about software."),
  writing: () => t("models.route.template.writingLabel", "Drafting, editing or translating text for people to read."),
};

export const moveLabel: Record<Move, () => string> = {
  earlier: () => t("models.route.moveEarlier", "Try earlier"),
  later: () => t("models.route.moveLater", "Try later"),
};

export function headerHint(p: Problem): string {
  return p.kind === "secretHeader"
    ? t("models.route.secretHeaderHint", "Routes can't read headers that carry credentials.")
    : t("models.route.headerNameHint", "Enter a lowercase header name, such as x-user-id.");
}
