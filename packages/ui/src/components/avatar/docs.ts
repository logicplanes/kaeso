import type { ComponentDocs } from "@logicplanes/taso/parts";

export const docs = {
  Avatar: {
    description:
      'A picture, or without one the first letter of the name, the same at every size; a picture gets a hairline so a light one keeps its edge. The outline says what it is: people are round, everything else is a cut square. What has no letter of its own shows an icon: an agent (`kind="agent"`) its bot face, a service account (`kind="service"`) its badge. With `agent`, a person\'s avatar carries the head of the agent that acted for them on its corner, for audit rows and activity. One that isn\'t `decorative` stands alone, so it says its name to the pointer too.',
    props: {
      agent:
        "The agent that acted for this person, with its name and model family id from the API: its head stands on the avatar's corner, and the name says both, such as `Ada Okafor via Release helper (Claude)`.",
      color:
        "The one colour a project or another named thing has everywhere, one of `SWATCHES`: without a picture the avatar is a flat tile of it, the same colour as its bars and legend entry. A picture that loads replaces it.",
      decorative: "Hides it from assistive technology, and leaves out the tooltip, when the same name is already written next to it.",
      icon: 'What stands on a `kind="service"` tile in place of the service account\'s icon, such as `icons.key` for a key that acts by itself.',
      kind: "A person (round), an organization or project (a cut square), a service account or another thing that acts by itself (an icon on a cut square), or an agent (a bot face on a cut square).",
      name: "The person's, organization's or agent's name; its first letter shows without a picture, and it is the accessible name.",
      size: "The diameter in pixels.",
      src: "The picture's address; without one, or when it fails to load, the letter shows, on the `color` if there is one.",
    },
  },
  "Avatar.Group": {
    description:
      'Overlapping avatars of people, each separated from the one under it by a 2px gap cut out of that avatar, so the gap shows whatever surface the group sits on (a hovered row, a card); then a "+3". Each says its name to the pointer; the "+3" names the rest, by keyboard too.',
    props: {
      children: "Content after the avatars, such as a button to invite more people.",
      max: 'Show at most this many; the rest become "+3", which names them in a tooltip.',
      people: "The people to show, in order.",
      size: "The diameter of each avatar in pixels.",
    },
  },
} satisfies ComponentDocs;
