import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Badge: {
    description:
      "A word beside a name that sets it apart from its neighbours: what kind it is, or what to look at. A cut plate, never a pill, so it doesn't look like a Tag one can press. A label longer than its room ends in an ellipsis and shows in full in a tooltip. A figure, such as how many or which version, is text; the state every row has is a `Status`.",
    props: {
      children: "The badge's text, one or two words.",
      hint: "Why it is there, in one sentence: shown in a tooltip under the pointer and by keyboard, and read out after the word. A finger can't open it, so nothing may stand only there.",
      tone: "What it says about the thing: `neutral` its kind, `info` news, `success` that it worked, `warning` to look soon, `danger` that it failed or is gone. The word says the same. `outline` and `ink` are deprecated: the next minor release removes them.",
      shrink:
        "Lets the badge give way first when its row runs short of room, for a label that can be long, such as a project's name: in a `List` row's `meta` the title then keeps a third of the row, and the badge's text ends in an ellipsis.",
    },
  },
} satisfies ComponentDocs;
