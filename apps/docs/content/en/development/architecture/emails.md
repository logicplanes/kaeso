---
title: Emails
description: How the gateway builds the emails it sends, for changes to the kaeso-mail crate.
order: 4
---

Every email Kaeso sends comes from `crates/kaeso-mail`: one layout, one stylesheet built from Kaeso's tokens, and one function per email in English, German and Simplified Chinese. [Email](../../self-hosting/email.md) covers what operators set up and see; this page covers the code.

## What an email is

| Part | In the sign-in email | Style |
| --- | --- | --- |
| Cover or band | The Kaeso wordmark on Kaeso's release art | Every email opens with artwork: announcements with a [cover](#covers), all others with a slim band of the same art |
| Where, when a notification is about an organization or project | Acme / Checkout | A grey pill, `caption`, tertiary, above the heading |
| A chip, on security, organization and alert emails | Security | A filled pill, `caption`, next to the place |
| Heading | Sign in to Kaeso | `title-lg` |
| One sentence | The link works once and expires in 15 minutes. | `body-lg`, secondary |
| Figures, when a report has them | 12,480 requests, 312 tool calls, $41.20 | Up to three outlined tiles, label above the value; side by side from 561px, stacked below |
| A meter, when a budget is partly used | 80% used | The percentage, a label and a bar in an outlined box |
| Details, when there are facts | Organization: Acme, Provider: Anthropic, Key: Production (…8QAA) | Label and value between hairlines in an outlined box, `small`, the label tertiary; names of models are pills |
| A table, when a report lists projects | Checkout, 9,120, $30.10 | An outlined box with a grey header row, numbers right-aligned in tabular figures, grouped under each organization's name when there are several; from 481px a bar shows each row's share of the largest |
| A list, when there are changes | What changed, then up to four lines of the release notes; in the digest, the lines under Acme or Acme / Checkout | An outlined box with a grey header row and a hairline between entries |
| One button | Sign in | The `xl` pill, ink on white, 48px tall |
| A second button, when there is more to read | Read the release notes | An outlined pill next to the button, below it on a phone |
| One quiet line | If you did not ask to sign in, you can ignore this email. | `small`, tertiary, in a grey panel |
| Footer | Sent by Kaeso at kaeso.example.com. | `caption` |

- **No card.** A single centered column, at most 560px wide, with left-aligned text, directly on the canvas: white in light mode, black in dark mode. Every box has the same hairline outline and 12px corners. Spacing follows the 8px grid, with more space between groups than inside them.
- **Small first.** The inline styles are the phone layout: 16px margins, a 24px heading, stacked tiles and full-width buttons. Media queries widen it from 481px and 561px, so a mail app that ignores them still fits a 320px screen, and Outlook for Windows gets the wide layout from its own style block.
- **Copy limits.** A subject of at most 60 characters without a period, a heading of at most 48, and sentences of at most 100. German and Chinese get 15% more: 69, 55 and 115. A test enforces the limits.
- **Details name the thing.** An email about a key, a budget or a model answers what, where and when on its own: a list of labels and values under the sentence names the organization, the project, the provider, the key and its last four characters, the amount used and when it resets, the provider's answer and the times. Each send site passes what it knows; the email never guesses.
- **No raw links.** The HTML never shows a URL; the button carries it. The plain-text part has the link in full on its own line, and it says the same words in the same order.
- **Footer.** "Sent by Kaeso at" the install's host, from `KAESO_PUBLIC_URL`. Notices also say why they arrived: security and organization notices are always sent, and alerts say how to turn them off. Notifications name the right that made the person get them, link to their settings and, unless they are security emails, to a one-click unsubscribe, which `List-Unsubscribe` and `List-Unsubscribe-Post` carry too.

The text and HTML of every email are snapshots in `crates/kaeso-mail/src/snapshots/`.

## How it is built

| File | Job |
| --- | --- |
| `templates.rs` | One function per email, which is the catalogue of [what Kaeso sends](../../self-hosting/email.md#what-kaeso-sends): subject, heading, sentence, button, quiet line and why it is sent, in each language |
| `notices.rs` | The notifications: one `Fact` per kind of event, rendered as `[Organization or project] fact` with the reason and links, and the daily digest |
| `locale.rs` | `Locale` (`en`, `de`, `zh-CN`), and dates and numbers as each language writes them |
| `layout.rs` | The shared layout, as HTML with maud and as plain text |
| `style.rs` | The values of `@logicplanes/kaeso-tokens` in its `token!` macro, each role's inline style, and the stylesheet. The layout never writes a colour or size of its own |
| `assets.rs`, `assets/` | The cover and band images and their SVG sources |
| `mailer.rs` | A queue of up to 1,024 emails, three retries after 1, 5 and 30 seconds, the SMTP, log and in-memory transports, and the MIME structure |

- **Email-safe HTML.** Tables give the structure, and everything that can be an inline style is one. A `<style>` block holds only color schemes, resets, the wider layouts and dark mode. Conditional comments give Outlook for Windows a fixed 560px column and Segoe UI for every element, since it draws a missing font in Times New Roman. No web fonts, external images, scripts or tracking pixels.
- **The buttons** are padded links with a full radius. For Outlook for Windows, which can't pad or round a link, each is a VML `roundrect` whose width comes from the label, so it never wraps.
- **Line breaks.** Headings and sentences keep a short hyphenated name, such as `ci-deploy` or `claude-opus-latest`, on one line, because mail apps would otherwise break it after the hyphen.
- **Escaping.** maud escapes the names people choose, such as organizations, keys and projects, in text and attributes. The only unescaped markup is fixed: the doctype, Outlook's conditional comments and the VML button, which escapes what it embeds. Tests send markup and quotes through every name.
- **MIME.** `multipart/alternative` with the plain text first, and an HTML part that carries the image it shows inline by `Content-ID`, the cover or the band, so mail apps don't list it as an attachment.

## Notifications

`services::notifications` in `kaeso-server` decides who gets a notification and when.

1. Every audit event is collected for the request or job that wrote it. The dispatcher runs once the request answered with success or the job finished, so a change that rolled back notifies nobody.
2. `dispatch::kinds` maps each audit `Action` to the kinds it notifies about, in one `match` without a wildcard, so a new action needs a decision. Events without an action call `system` directly: a connection or provider account that signs out, a held tool, a provider key refused three times in a row, a finished export, a hard budget used up and a new release.
3. Recipients come from rights, never from role names: the rights of the kind in `kaeso-core`'s notification catalogue, held in the organization or project, the instance admins, or the person the event is about. The person who acted is left out, except for security emails.
4. Each person's setting chooses now, daily or off, and a muted organization stops all but security emails. `notifications_sent` keeps one email per subject and day, and past 20 immediate emails an hour the rest go to `notification_digest`.
5. The `notifications` job runs every minute. At 8:31 in the install's time zone it sends waiting digests, on the 1st the monthly cost report and on Mondays the weekly summary. The weekly summary names the week and each organization, and its button opens the usage of that week; a digest line keeps the organization and project it was about, so the digest groups its lines by them.

Before the emails, a notice about an organization or project is queued for the organization's [webhooks](../../console/webhooks.md), whatever anyone chose for their emails, and the `webhooks` job sends it (`services::webhooks`).

## Languages

`services::mail_lang` in `kaeso-server` picks the language. The person's choice in their account settings wins (`users.locale`; `null` means Automatic). Otherwise it takes the first language Kaeso writes from the `Accept-Language` of the request that caused the email.

If the database can't answer, the fallbacks decide, so the lookup never stops an email. [Email](../../self-hosting/email.md#languages) has the rules for each kind of recipient.

Each email's function has one `match` on the language, with whole sentences and values put in by name, never fragments joined together. German addresses people with "Sie". Chinese uses "您", full-width punctuation, and a space between Chinese and Latin words or digits, which `locale::zh` puts at the seams. Dates and numbers follow the language, and spend and costs are in the organization's currency, with a symbol for dollars, euros and pounds and the code for any other; a spend budget names its currency's code, such as `40 EUR`:

| | English | German | Chinese |
| --- | --- | --- | --- |
| Date | `14 Oct 2026` | `14. Okt. 2026` | `2026年10月14日` |
| Month | `October 2026` | `Oktober 2026` | `2026年10月` |
| Amount | `1,250` | `1.250` | `1,250` |
| Money | `$1,250.00`, `€1,250.00`, `CHF 1,250.00` | `1.250,00 $`, `1.250,00 €`, `1.250,00 CHF` | `$1,250.00`, `€1,250.00`, `CHF 1,250.00` |
| Percentage | `80%` | `80 %` | `80%` |

## Covers

Announcements open with a cover: invitations, sign-up and setup links, the test email, a new app, an accepted invitation, the weekly summary, the digest, the monthly cost report, and a new or installed version. Every other email opens with a band, a 560×96 strip of the same art with the wordmark on the left, one light per kind: requests such as sign-in links, security, organization, alerts and notifications.

Each cover is Kaeso's release art in its current theme, the glow: a black ground lit by one colored light, drawn by `drawReleaseArt` in `packages/ui` in its wide shape, with the white wordmark in the center. A self-hosted install's address may be internal, and many mail apps block remote images, so the image travels inside the email. It is a baseline JPEG at twice its display size, 560×240 for a cover, under 40 KiB, with alt text in each language; JPEG keeps the smooth light in a fifth of a PNG's bytes. It holds no text but the wordmark, so it needs no translation and looks the same in light and dark. `scripts/mail-covers.mjs` writes the SVGs, a test next to it checks them against the release art, and the assets test renders the JPEGs from them without the art's grain, which would add a third to their size. To draw them again after the release art changes:

```bash
node scripts/mail-covers.mjs
KAESO_UPDATE_MAIL_ASSETS=1 cargo test -p kaeso-mail assets
```

The email about a new or installed version opens with that release's own glow instead: the artwork update.kaeso.app chose for it, which the gateway stores and the console's release banner and kaeso.app draw too. `crates/kaeso-mail/src/glow.rs` draws it as `scripts/mail-covers.mjs` would, from the lights in `assets/glows.json`, renders it the same way, keeps it under 40 KiB and draws it once per release. Tests hold the drawing to the script's byte for byte, through the five covers and `assets/release-covers.json`, 96 samples across every light, both of which the script writes. A release with no glow stored, such as one the gateway saw before it knew the style, keeps the fixed release cover. The cover's alt text names the release's light.

The email about a new version writes the version as text, not into the cover. It lists the first four changes of the release notes and how many more there are, says whether the release installs by itself in the update window, from the updates page or by hand, and links to the notes.

## Dark mode

Kaeso sets dark mode itself instead of leaving it to each mail app's inversion. Mail apps fall into three kinds, and each gets its own layer:

1. **Apps that follow `prefers-color-scheme`**, such as Apple Mail and Thunderbird. The document declares both color schemes, so they don't invert it, and `@media (prefers-color-scheme: dark)` switches every role to its dark token with `!important`.
2. **Outlook.com and the new Outlook**, which darken emails themselves and mark what they recolor with `data-ogsc` and `data-ogsb`. The same rules under those attributes replace their guesses with Kaeso's dark values.
3. **Apps that invert without asking**, such as the Gmail apps. The light design is built to survive inversion. Its text is near-black, its button becomes the dark theme's light pill, and the cover and band are images on black, which stay as they are.

The stylesheet comes from the same token macro as the inline styles. Tests check that every dark rule is `!important` and that every role has a rule in each layer.

## Preview emails

The [development stack](../stack.md) includes Mailpit, whose web interface at http://127.0.0.1:58025 has an HTML compatibility check and a dark preview. Send every email in every language to it:

```bash
cargo test -p kaeso-mail --test smtp
```

The test checks that each email arrives with both parts and exactly the images it shows inline, and that Mailpit's HTML check reports enough support across mail apps. It then deletes its messages. `KAESO_TEST_SMTP_URL` and `KAESO_TEST_MAIL_API` point it elsewhere.
