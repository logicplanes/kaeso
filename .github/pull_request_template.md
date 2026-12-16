## What people notice

<!-- What changes for people who use, run or build on Kaeso, then why. A breaking change starts with "Breaking:" and what people must do. -->

## Security

<!-- Who can call this and with whose authority; what input crosses a trust boundary and where it is checked; whether one organization, project or person can reach another's data; what new reaches the network; that secrets stay out of logs, errors, URLs and telemetry; what bounds size, time and count. -->

## Testing

<!-- The commands that ran and what they showed, the test that failed before the change, what couldn't run and why, and numbers before and after for a hot path. -->

## Pictures

<!-- Before and after for every visible change, from `pnpm shots`: light and dark, phone and desktop, German and Chinese where words change, WebKit. Otherwise: nothing people see changes. -->

## Checklist

- [ ] The definition of done in `AGENTS.md` passes, and I ran what I changed
- [ ] A test failed before the change and passes after it; no check was weakened and no coverage threshold lowered
- [ ] I read the whole diff as a reviewer would; a large or sensitive diff had an independent review
- [ ] The title is the changelog's line: one sentence that says what changed for people who use, run or build on Kaeso
- [ ] The pull request holds one change; one that builds on an unmerged pull request is stacked on it with `gh stack`
- [ ] `openapi.json` is regenerated and the console updated when the Platform API changed
- [ ] New wire fields have a fixture with provenance and a row on the dialect's mapping page
- [ ] New text and changed pages exist in English, German and Simplified Chinese
- [ ] The documentation in `apps/docs/content` is updated, or no change is needed
- [ ] No hosts, accounts, keys or usage in the code, the pictures or this text, and no other products' names but those Kaeso works with
