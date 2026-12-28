import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Banner: {
    description:
      "A notice that stays as long as what it says is true: one flat plate for every tone, and before the words a mark, the only thing in the tone's color. `neutral` is how something is, `info` is news, `warning` means look soon, `danger` that something failed or will be lost, `success` that something works now. A title leads in medium with one quieter sentence under it; a message alone is set in full color. Where the banner has room the actions stand at its end, otherwise under the words, starting where the words start. It measures its own room, not the window's.",
    props: {
      actions: "`sm` buttons for what to do about it: at the end, or under the words when the banner is narrow.",
      children: "The message, with actions if it needs them.",
      icon: "An icon in place of the tone's own, for a thing that has one, such as an update.",
      layout:
        "Among cards, sections and fields (`inline`), above a list or table that runs from edge to edge (`list`), or across the top of the panel for what holds on every page (`full`).",
      loading: "A spinner in the icon's place while the banner waits for something, such as a first request; the words say for what.",
      onDismiss:
        "Shows a dismiss button on `neutral` and `info` banners. Success, warning and danger banners stay until their cause changes, so they ignore it and warn in development.",
      title: "The banner's heading.",
      tone: "The kind of message, from neutral information to a danger warning.",
    },
  },
} satisfies ComponentDocs;
