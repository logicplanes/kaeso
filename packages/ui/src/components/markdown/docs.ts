import type { ComponentDocs } from "@logicplanes/taso/parts";

export const docs = {
  Markdown: {
    description:
      'A text with headings, lists, tasks, tables, quotes, code and links, as a model or a person wrote it, drawn to be read by the paragraph. Text, code and tables end on one edge; only a table or a line of code that needs more room goes on to the end of its column, and scrolls there. HTML stays text, except a `<br>` in a table\'s cell; links open only for http, https and mailto, in a new tab; images are links and never load, unless `pictures` knows them. A list that is marked and copied keeps its numbers and marks. While a text arrives, marks that have no partner yet are never seen. A long text shows its beginning until "Show all".',
    props: {
      collapseAfter: 'Texts longer than this many characters show their start and "Show all" (24,000 by default; 0 never collapses).',
      headingLevel: "The heading level `#` becomes (3 by default: below a page's and a section's own headings).",
      pictures:
        "Where a picture alone in its paragraph is loaded from, by the address the text gives it; without an answer it stays a link. For a text whose pictures the page itself serves. Keep the function the same between renders.",
      size: "How much the text matters where it stands: `lg` for an answer one came to read, `body` beside other things, `small` under something else.",
      streaming:
        "The text is still arriving: nothing collapses, marks without a partner are closed, and each update reads only the last blocks again, so a long reply stays cheap to follow.",
      text: "The Markdown source. HTML in it stays text.",
      tone: "`secondary` for what one reads second, such as the thinking before an answer.",
      trailing: "Drawn inline after the last word of a paragraph, heading or list item (never on a line of its own).",
      wrapCode: "Long code lines wrap instead of scrolling sideways (narrow columns).",
    },
  },
} satisfies ComponentDocs;
