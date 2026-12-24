import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Icon: {
    description:
      "The one way to draw an icon: Kaeso's own line drawings in currentColor, whose even line of 1.2 to 1.5px matches the weight of the text beside them. When the icon changes, as Copy turns to Copied, the old one shrinks out and the new one grows in.",
    props: {
      icon: "An icon from `icons` in `@logicplanes/kaeso-ui`, or one of the drawings in `@logicplanes/kaeso-ui/drawings`.",
      filled:
        "Draws the filled form, which marks the selected page: the body is filled and its details are cut out. An icon without a body gets a heavier line.",
      label: "When set, the icon is announced with this name; otherwise it is decorative and hidden.",
      size: "The icon's size on the type scale.",
    },
  },
} satisfies ComponentDocs;
