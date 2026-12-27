import type { ComponentDocs } from "../../component-docs.js";

const GONE = "The next minor release removes it with `FlowWorkspace`.";

export const docs = {
  FlowCanvas: {
    description:
      'A route drawn as a tree, top down: the start, then each step with its branches side by side under it, and a model\'s fallback straight under the model on a dashed line, so a chain reads in the order its models are tried and a route stays as narrow as its widest row of steps. The layout is computed, never measured, so it is the same at every zoom. Drag the ground or scroll to move around; ⌘ or Ctrl with the wheel, a pinch or the buttons at the foot zoom between 25% and 150%. The first view keeps every step readable, so a large route shows its start; "Fit to view" shows all of it. It fits again whenever the canvas changes size until the person moves it, and keeps the view when the route changes. Over a route that is all in sight the wheel scrolls the page. The steps are one tree for the keyboard and screen readers, and the focus stays in it when a step is added or removed. With `readOnly` it is a drawing for a page of text.',
    props: {
      addMenu:
        "Turns editing on: the word on every connection becomes a button with a +, and an open slot a button that says what it adds; each opens a menu with these items. Called with the connection's `edge` id and `insert`: false for an open slot, true for the button that puts a step before the connection's step. Without it, open slots are not drawn.",
      "aria-label": 'The accessible name: what the route belongs to, such as "Route of fast".',
      background: "The quiet ground, or the page's own.",
      busy: "A request is on its way along `trace`: its lines without a `tone` run as moving dashes, or pulse with reduced motion, and the tree is marked busy. Turn it off once the request answers.",
      inspector:
        "What stands beside the canvas and edits the selected step, usually a `FlowCanvas.Panel`. From `lg` it is a column at the right that scrolls by itself; below, it follows a canvas of 400px, or half the screen on a shorter one, and the page scrolls. The canvas then fills the page under its header, so it belongs in a column that fills the page.",
      inspectorLabel: 'The inspector\'s accessible name as a region, such as "Step settings".',
      nodeActions:
        "Menu items for a step, behind a button that comes with the pointer, the keyboard's focus or the selection, and opened with Shift F10 or the context-menu key. Return nothing for a step without actions, such as the start.",
      onDelete: "Called with a step's id when Delete or Backspace is pressed on it.",
      onSelect: "Called with a step's id when it is clicked or chosen with Enter or Space, and with null when the ground is clicked or Escape is pressed.",
      readOnly:
        "A drawing to look at, in a text or a card: as high as the route, at its own size, without zoom, dragging or selection. Wider than its place it scrolls sideways. `trace` and `busy` still work; whatever edits is ignored.",
      root: "The start of the route. Each node has `kind` (what it is, in a word: shown where there is no `subtitle`, else only read aloud), `title`, an optional `subtitle`, `leading` (such as a provider badge), `status` (a word and a tone: `danger`, `warning` and `success` also ring the step), `badge` (a short word where a status would stand, such as its try), `terminal` (a model: its one connection is its fallback, drawn straight under it, with an open slot just below the model) and `children`: connections with an `id`, a `label`, a `variant` (`fallback` draws a dashed line), a `tone` (`success`, `warning` or `danger`: on a traced path, the line takes that color, such as the status a tried step answered with) and the `node` they lead to; a connection without a node is an open slot.",
      selected: "The id of the selected step, which is filled; the view moves to show it when it changes.",
      trace:
        "The ids of the steps one request passes, such as from a dry run: they and the lines between them stay strong, and every other step sinks into the ground, still readable. When its last step changes, the view moves to show that step. Leave it out to draw the route evenly.",
    },
  },
  "FlowCanvas.Panel": {
    description: "One section of the inspector: a title with actions beside it, a line of description, then the fields.",
    props: {
      actions: "Buttons beside the title, such as Remove step.",
      children: "The fields, 20px apart.",
      description: "One sentence under the title.",
      title: "The section's heading.",
    },
  },
  FlowWorkspace: {
    description: "Deprecated: pass `inspector` to `FlowCanvas`, with a `FlowCanvas.Panel` in it. The next minor release removes it.",
    props: { children: "The canvas." },
    deprecated: {
      panel: `The inspector; \`inspector\` on \`FlowCanvas\`. ${GONE}`,
      panelLabel: `The inspector's accessible name; \`inspectorLabel\` on \`FlowCanvas\`. ${GONE}`,
      width: `The inspector's width from \`lg\`; on \`FlowCanvas\` it has one. ${GONE}`,
    },
  },
  "FlowWorkspace.Panel": {
    description: "Deprecated: `FlowCanvas.Panel` takes the same props. The next minor release removes it.",
    props: {
      actions: "Buttons beside the title.",
      children: "The fields.",
      description: "One sentence under the title.",
      title: "The section's heading.",
    },
  },
} satisfies ComponentDocs;
