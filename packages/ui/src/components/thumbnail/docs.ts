import type { ComponentDocs } from "@logicplanes/taso/parts";

export const docs = {
  MediaView: {
    description:
      "An image, an audio clip, a video or a file someone sent or a model made, with its name, what it is and a download. An image is whole, never cropped, on a soft plate, and opens in a window as large as it fits; one much higher than wide opens at its full width and scrolls. Audio and video play in the browser's own player. A file that can only be downloaded, one the browser can't open and one that wasn't kept are the same plate with a mark, the name and what is known. Several stand in a grid of two columns: an image takes one, everything else both.",
    props: {
      alt: "What an image shows, for screen readers, when the label only names it: the prompt it was made from.",
      detail: "What the file is, after its name: its format, dimensions and size, and why it isn't there.",
      download: "The address the download saves from, when it isn't the one shown or played, such as a blob: URL beside an image's data: URL.",
      filename: "The name the download saves under; without it the browser chooses one.",
      kind: "What the file is: an image, audio, a video, or a file that can only be downloaded.",
      label: "The file's name, or what it is where it has none: under the image, over its window and the player's accessible name.",
      size: "How large it stands: a file among others, or what somebody came for, as wide as its place.",
      src: "The file's address: a data: URL for an image, a blob: URL for audio and video where the content security policy allows no other. Without one, such as for a file that wasn't kept, there is no download.",
    },
  },
  Thumbnail: {
    description:
      "Deprecated: the next minor release removes it. MediaView shows an image whole, with its name and a download. A square image someone sent, cropped to fill; when it can't load, its text alternative shows instead.",
    props: {
      alt: "What the image shows, read by screen readers and shown in its place when it can't load.",
      size: "The width and height: 64, 120 or 160 pixels.",
      src: "The image's address, including a data: URL.",
    },
  },
} satisfies ComponentDocs;
