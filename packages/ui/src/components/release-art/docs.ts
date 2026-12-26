import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  ReleaseArt: {
    description:
      "Used inside Kaeso; no component to choose. A release's artwork, drawn from a stored art spec or a seed. New releases, and any release without a stored spec, glow: the eyebrow and title as one name, centred in white on a dark ground lit by one bloom of one of twelve lights. Stored specs of earlier releases draw flat geometric art in one of eight styles, with the title in a corner.",
    props: {
      seed: "What the artwork is drawn from when there is no `art`, e.g. `0.1.0`; the same seed always draws the same picture.",
      art: "The release's stored artwork, e.g. from `nextReleaseArt`; it always draws the same picture and wins over `seed`.",
      src: "An image of the release's stored artwork, e.g. `https://update.kaeso.app/art/0.1.0.svg`, shown in the frame instead of the drawn picture, which takes its place if the image doesn't load.",
      label: 'What the picture shows, read by screen readers: "Kaeso 0.1.0".',
      title: "Large text on the artwork, e.g. the version number; a glow sets it after the eyebrow on one centred line.",
      eyebrow: "Small text above the title, e.g. “Kaeso”; a glow sets it before the title on one line.",
      shape: "The artwork's aspect ratio.",
      flush:
        "Drops the rounded corners and outline and fills the height it is given, cropping to its shape, for artwork that meets the edges of the surface it sits in, such as the head of a dialog.",
    },
  },
} satisfies ComponentDocs;
