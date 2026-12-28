# Writing

Clear enough to act on, exact enough to trust, and calm enough to stay out of the way. These are the rules that interface copy meets every day.

## Rules

- **Sentence case** everywhere: buttons, titles, menu items, column headers.
- **A verb first on buttons**: "Create key", "Add model", "Disable". Never "OK" or "Submit".
- **No exclamation points, no emoji**, no jokes, no congratulations.
- **Errors say what did not happen and what to do next**: "Couldn't reach the provider. Check the provider key, then try again."
- **Name the object**: "Key copied", not "Copied to clipboard".
- **Toasts are one sentence.** A confirmation, a warning or progress reads as a phrase without a final period: "Key revoked", "Password changed; sign in with the new one". An error ends with a period, like the gateway's messages: "The email or password is wrong."
- **Use Kaeso's terms**: key, provider key, project, organization, model, alias, limit, budget, request log.
- **Realistic data in examples**, never lorem ipsum.
- **Straight apostrophes** in English: "Couldn't load these rows", "the key's name", never `’`.

## Labels and placeholders

A label names the field; a placeholder shows an example, never the label. Hints say what the value is used for. Required fields are the default; optional ones say "Optional".

| Do                                    | Avoid                                     |
| ------------------------------------- | ----------------------------------------- |
| Name, with placeholder "checkout-web" | Placeholder "Enter key name" and no label |
| "Used in request logs and alerts."    | "Please enter a valid name."              |

## Empty states

An empty state says what will appear and how to make it appear, in one sentence, with one action. No illustration. Where a page's list or table would be, the list draws four faint, still rows of its own shape and the words sit between them, so the place reads as itself. A page or a sheet without a list centres them, two fifths of the way down, under the place's own icon. Everything smaller (a section, a card, a list in a card, a cell, a sheet's tab) says it in one quiet line on the text's edge (`size="compact"`): what adds the first stands on the section's heading line, never in the middle under it, and only what is about the line itself, such as Try again or Clear search, stands at its end. When the page's header already has the action, the empty state doesn't repeat it: it explains, and links to read more.

- **Nothing yet:** what the place holds and how it fills ("Keys let apps call the gateway; each request names one.").
- **Nothing matches:** the filter is the reason; name it and offer to clear it ("No keys match “ci”." with Clear search, or Clear filters when filters narrow the list). Every one has that way out.
- **No access:** which right is missing and who can give it.
- **Couldn't load:** what failed, the gateway's reason when it gave one, and Try again.

| Do                                                                | Avoid                  |
| ----------------------------------------------------------------- | ---------------------- |
| "No requests yet. Send a request with a key and it appears here." | "Nothing to see here!" |

## Destructive actions

Say the consequence in plain words before the action. The button repeats the verb: "Archive project", "Delete key". Reversible actions skip the confirmation and offer Undo in the toast.

## Numbers and units

Units sit next to numbers: `$1,284.50`, `18.4M tokens`, `840 ms`. Money keeps the decimals the API sent; an amount below the smallest place shown reads `< $0.000001`, never `$0.000000`. Counts round only for display, keep at least three significant digits (`1.23M`, `1.02亿`) and show the exact value in a tooltip.
