import type { ComponentDocs } from "@logicplanes/taso/parts";

export const docs = {
  Logo: {
    description:
      'Kaeso\'s own logo, in the color of the text around it. A page or an app shows `Logo.Wordmark` with `size="nav"`, alone and at the top left; `Sidebar.Brand`, `AppFrame` and `AuthLayout` bring it with them. `Logo.Mark` is the sign without the name, `Logo.Icon` the same sign cut to a square, and `<Logo />`, or `Logo.Lockup`, both together, for pictures outside an interface.',
    props: {
      decorative: "Hides it from assistive technology when the same information is already written next to it.",
      size: 'The height; the width follows. The wordmark has a size of its own for the top of a page, `size="nav"`.',
      title: "The accessible name. Pass `decorative` when the name is visible next to it.",
    },
  },
} satisfies ComponentDocs;
