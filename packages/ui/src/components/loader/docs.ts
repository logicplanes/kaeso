import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Loader: {
    description:
      'Says that something is under way, beside its words ("Checking the address…") or alone in a page or an area nobody knows the shape of yet. Its place is kept while it waits out `delay`, so nothing moves when it shows, and it comes gently, so work that ends right after is no flash. The status region is there, empty, from the start, and its words arrive when the spinner shows, so screen readers announce them.',
    props: {
      delay:
        "Waits before the spinner and its label show, so quick work shows nothing: the library's 300ms by default (`useDelayedLoading`), a number of milliseconds, or `false` to show at once.",
      hideLabel: "Keeps `label` for assistive technology only, where the page around it already says what is happening.",
      label: 'What is under way, shown beside the spinner ("Checking the address…"); without one, "Loading" is announced in the provider\'s language.',
      loading: "Whether the work is underway; true by default. With `delay` and `minDuration`, it times the spinner.",
      minDuration: "Once shown, they stay at least this many milliseconds: 400 by default, 0 with `delay={false}`.",
      size: "`sm` beside words, `xs` beside small ones, `lg` where it stands alone. `xl` is deprecated: the next minor release removes it.",
    },
    deprecated: {
      tone: "Leave it out: a loader has the color of secondary text. The next minor release removes it.",
    },
  },
  Spinner: {
    description:
      "Kaeso's spinner: three routes on a ring, the lead in full color and the two behind it fading, advancing a third of a turn per 600ms beat on the pulse easing. Only the svg turns (a composited transform). With reduced motion it holds still and the light passes from route to route instead. The routes are one 84° arc, turned 120° and 240°, with 36° between them, so the gaps stay open at 12px. The turns, the fill and a 1.5px stroke that keeps its width at every size come from kaeso.css. It takes the current color: in a button, the button's. It is silent and shows at once: a part of a control that says itself that it is busy. On its own, use `Loader`.",
    props: {
      size: "`xs` and `sm` in controls, `md` in `xl` ones, `lg` alone. `xl` is deprecated: the next minor release removes it.",
    },
    deprecated: {
      label: "Use `Loader` with `label` and `hideLabel`: it waits out the delay, and screen readers announce it. The next minor release removes it.",
    },
  },
} satisfies ComponentDocs;
