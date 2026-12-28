import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  QRCode: {
    description:
      "A code for a phone's camera. It is dark on white in both themes, since many cameras can't read a light code on a dark ground. Beside it, offer the same as words to copy and a link: nobody can scan the screen they hold in their hand.",
    props: {
      expired:
        "Once the code no longer works: a `Button` that gets a new one. It takes the code's place, so nothing moves and nobody scans a code that leads nowhere.",
      label: 'What it is for, read by screen readers: "QR code to add Kaeso to an authenticator app".',
      value:
        "What the code holds: an address, or an `otpauth://` URI. The shorter it is, the sooner a camera reads it. Leave it out while it is still loading, and a placeholder keeps its place.",
    },
    deprecated: {
      size: "Leave it out: every code is 160px. The next minor release removes it.",
    },
  },
} satisfies ComponentDocs;
