import type { ComponentDocs } from "@logicplanes/taso/parts";

export const docs = {
  StepDialog: {
    description:
      "A form split into steps, one question at a time, like sign-in: the task and the count of its steps in one quiet line, the step's title as the headline, its fields, Back and Continue, the action on the last step. Also a list to choose from and what follows from a choice: a first step without a title is the dialog itself, under its own title. Enter in a single-line field and ⌘/Ctrl+Enter continue. The dialog takes each step's own height in 200ms from the size it has, in the middle of the window all the way. The new step drifts in from the side it comes from. With `result`, what the last step made (a key shown once) takes the steps' place in the same dialog, at its own size. Continue moves the focus into the step it shows (its first field; without one, the primary action, or Back when the last step destroys), Back to where the step was left, scrolled as it was, and a screen reader hears which step it is. Inside a step, `useStepDialog()?.advance()` continues as Continue would, once the step is no longer blocked: a choice that answers the step, like a provider tile, moves on in one press.",
    props: {
      counted:
        "Whether it says which step of how many this is. Turn it off while the answer to a step decides how many follow, so the total never changes under someone.",
      defaultStep: "The index of the step it opens on.",
      inline: "Render without a portal and backdrop, for documentation and state matrices.",
      onOpenChange: "Called when it opens or closes.",
      onStepChange: "Called with the id of the step Continue or Back goes to.",
      onSubmit: "Called when the last step is submitted.",
      open: "Whether it is open, when you control it.",
      refusedStep:
        "The id of the step holding a field the submission was refused for, such as a name the server turned down: the dialog goes back to that step and focuses its first field, where the field shows the error.",
      result:
        "What the last step made, shown in the same dialog once it exists: its title, description, content, footer and size. Pass it after `onSubmit` succeeds, such as the created key with SecretReveal.",
      size: "The dialog's width.",
      step: "The id of the step shown, when you control it: a row or a link in a step can lead to one of several next ones. Give `steps` as far as they are known, the list alone, then the list and what was chosen, with `counted` off.",
      steps:
        "The steps, each with its title, content and whether it can be continued. A single step, or the first of steps that aren't counted, needs no title: the dialog's names it. With `blockedReason`, Continue waits, and Enter shows and announces the reason beside the buttons. `onContinue` checks a step before the next opens, such as asking a server, and `continueLabel` names that check: \"Detect settings\". `toolbar` stays under the heading while the step scrolls, such as a search. `footerStart` is another way of doing the task, at the foot's start. `actions` is what else can be done with the step, such as clearing a selection: on the first step it takes Cancel's place, so leave it out while there is nothing to do. With `finishLabel` (\"Create now\"), a phone offers to submit from this step where Cancel stands otherwise, while no later step is blocked; say beside it what the later steps will be.",
      submitLabel: 'The last step\'s button: "Create key". Without it the step has none, such as a list whose rows have their own.',
      submitting: "Shows that the submission is underway; until it ends, the dialog stays open and Back and Cancel wait.",
      title: 'What the whole dialog does: "Create key".',
      unsaved:
        "The question to ask when closing now would lose what a person entered. While it is set, Escape, the close circle and a press outside ask it first; a Cancel button closes at once. `null` says that nothing is lost: a dialog with a single step then closes with a press outside too. Without it, with more than one step, with the `danger` tone or with a `result`, a press outside does nothing.",
      tone: "`danger` for an action that destroys something: the last step's button turns red.",
    },
  },
} satisfies ComponentDocs;
