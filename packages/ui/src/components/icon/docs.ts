import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Icon: {
    description:
      "The one way to draw an icon: Kaeso's own line drawings in currentColor, whose even line of 1.2 to 1.5px matches the weight of the text beside them. When the icon changes, as Copy turns to Copied, the old one shrinks out and the new one grows in.",
    props: {
      icon: "An icon from `icons` in `@logicplanes/kaeso-ui`, or one of the drawings in `@logicplanes/kaeso-ui/drawings`. `iconMeanings` says what each stands for.",
      filled:
        "Draws the filled form, which marks the selected page: the body is filled and its details are cut out. An icon without a body gets a heavier line.",
      label: "When set, the icon is announced with this name; otherwise it is decorative and hidden.",
      size: "`sm` beside text, `xs` in a small mark or a control of 24px, `lg` in a control of 48px and in a phone's menu.",
    },
  },
} satisfies ComponentDocs;
