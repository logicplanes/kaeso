import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  AuthLayout: {
    description:
      "Sign-in and setup: no chrome, a centered 400px column on the panel, from 640px on a cut plate with a hairline ring, with the title and description centered above the form. The wordmark sits top left exactly where the sidebar header puts it in every other layout: as far in as it is down (28px; centered in a 52px row 8px from the top).",
    props: {
      children: "The form or the page's one action; leave it out when the title and description say everything.",
      description: "One sentence under the heading.",
      footer: "Content under the form, such as a link to sign up; centered in the column, also when it wraps.",
      title: "The page's heading.",
    },
  },
  Section: {
    description:
      "A section of a page, as kaeso.app heads one: a title-sm heading with an optional sentence under it and actions at the end of its row, standing on a 1px rule in the strong line colour. No frame: the content follows 16px under the rule. The title keeps 240px beside the actions before they wrap under it, and actions wider than the row wrap among themselves.",
    props: {
      actions: "Actions at the end of the heading row.",
      children: "The section's content.",
      description: "One sentence under the heading.",
      rule: "The 1px rule under the heading. Turn it off above content that draws its own frame, such as a Dashboard.",
      spacing:
        "The space above the section: the default, or none. `settings` is a section of `AppFrame.Settings`: where the page is wide enough, its heading and actions stand in a 240px column beside its rows, without the rule.",
      title: "The section's heading.",
    },
  },
  SplitView: {
    description:
      "Main content and a 320px aside, separated by space and a subtle vertical line. On wide screens the aside stays in view while the main content scrolls.",
    props: {
      aside: "The side column; it moves under the content on phones.",
      children: "The main content.",
    },
  },
} satisfies ComponentDocs;
