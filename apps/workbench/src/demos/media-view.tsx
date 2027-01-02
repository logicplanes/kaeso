import type { ReactNode } from "react";
import { MediaView, Text } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "MediaView",
  description: "A picture, a sound, a video or a file that somebody sent or a model made, with its name and a download.",
  group: "Requests and routes",
  entry: "thumbnail",
  import: "MediaView",
  a11y: [
    "The label is required: it names the picture, its window, the player and the download, so a list of links reads “Download Receipt”, not “Download”.",
    "Give `alt` where the label only counts, such as “Image 2”: say what the picture shows.",
    "A picture opens from a button named after it; Escape closes the window and brings the focus back.",
    "Audio and video use the browser's own controls, which work with the keyboard and assistive technology.",
  ],
  dos: [
    "Pass the format, dimensions and size as the detail, so people know what a download holds.",
    "Show a file you no longer have too, without an address, and say in the detail why it isn't there.",
  ],
  donts: ["Don't pass an address from logged or pasted content without checking its type: an SVG or HTML file is a document, not an image."],
  instead: [
    { when: "Files that wait to be sent with a prompt", use: "composer" },
    { when: "The picture of a person or an organization", use: "avatar" },
    { when: "What a model wrote", use: "response-view" },
  ],
};
export const examples = [{ id: "sent", title: "Files sent with a message", fn: "Sent" }];
export const kinds = [
  { name: "A picture", says: "that is always seen whole, and larger when pressed", fn: "Image" },
  { name: "A video", says: "in the browser's own player", fn: "Video" },
  { name: "A file", says: "that can only be downloaded", fn: "File" },
  { name: "A sound", says: "in the browser's own player too", fn: "Audio", wide: true },
  { name: "As wide as its place", says: "for what somebody came for, such as pictures a model made", fn: "Large", wide: true },
];
export const conditions = [
  { name: "The browser can't open it", fn: "Broken" },
  { name: "Not there any more", fn: "NotKept" },
  { name: "A long name", fn: "Long" },
  { name: "Much higher than wide", fn: "Tall" },
];

function Files({ children }: { children: ReactNode }) {
  return <div className="grid w-480 max-w-full grid-cols-2 gap-16">{children}</div>;
}

export function Sent() {
  return (
    <div className="flex w-480 max-w-full flex-col gap-12">
      <Text className="mx-12">My parcel arrived like this, and something rattles in it. What can I do?</Text>
      <Files>
        <MediaView src="/demos/parcel.svg" label="Parcel" alt="A cardboard box with a hole in its side" detail="JPEG, 214 KB" filename="parcel.svg" />
        <MediaView src="/demos/receipt.svg" label="Receipt" alt="A receipt from Northwind Labs" detail="PNG, 48.0 KB" filename="receipt.svg" />
        <MediaView kind="audio" src="/demos/rattle.mp3" label="Rattle" detail="MP3, 15.2 KB" filename="rattle.mp3" />
        <MediaView kind="file" src="/demos/receipt.svg" label="terms-of-sale.pdf" detail="PDF, 90.0 KB" filename="terms-of-sale.pdf" />
      </Files>
    </div>
  );
}
export function Image() {
  return (
    <MediaView src="/demos/parcel.svg" label="Parcel" alt="A cardboard box with a hole in its side" detail="JPEG, 1,200 × 900, 214 KB" filename="parcel.svg" />
  );
}
export function Audio() {
  return <MediaView kind="audio" src="/demos/rattle.mp3" label="Rattle" detail="MP3, 15.2 KB" filename="rattle.mp3" />;
}
export function Video() {
  return <MediaView kind="video" src="/demos/parcel.webm" label="Unpacking" detail="WebM, 11.5 KB" filename="unpacking.webm" />;
}
export function File() {
  return <MediaView kind="file" src="/demos/receipt.svg" label="invoice.pdf" detail="PDF, 90.0 KB" filename="invoice.pdf" />;
}
export function Large() {
  return (
    <div className="grid w-560 max-w-full grid-cols-2 gap-16">
      <MediaView size="lg" src="/demos/parcel.svg" label="Image 1" alt="A cardboard box with a hole in its side" filename="image-1.svg" />
      <MediaView size="lg" src="/demos/screenshot.svg" label="Image 2" alt="A settings screen" filename="image-2.svg" />
    </div>
  );
}
export function Broken() {
  return <MediaView src="data:image/png;base64,AAAA" label="scan.png" detail="PNG, 37 B" />;
}
export function NotKept() {
  return <MediaView label="Image" detail="PNG, 2,048 × 1,536, 2.3 MB, not kept" />;
}
export function Long() {
  return (
    <MediaView
      kind="file"
      src="/demos/receipt.svg"
      label="quarterly-provider-spend-by-project-2026-q3-final-reviewed.pdf"
      detail="PDF, 1.4 MB"
      filename="quarterly-provider-spend-by-project-2026-q3-final-reviewed.pdf"
    />
  );
}
export function Tall() {
  return <MediaView src={TALL} label="Page" alt="A web page, from its top to its foot" detail="PNG, 1,080 × 5,200, 391 KB" filename="page.svg" />;
}

const TALL = `data:image/svg+xml,${encodeURIComponent(
  `<svg xmlns="http://www.w3.org/2000/svg" width="1080" height="5200"><path fill="#fff" d="M0 0h1080v5200H0z"/>${Array.from(
    { length: 12 },
    (_, i) =>
      `<path fill="#111" d="M80 ${100 + i * 425}h${420 - (i % 3) * 60}v32H80z"/><path fill="#ccc" d="M80 ${170 + i * 425}h920v14H80zm0 34h860v14H80zm0 34h${600 + (i % 4) * 70}v14H80z"/><path fill="#e8eefc" d="M80 ${290 + i * 425}h920v150H80z"/>`,
  ).join("")}</svg>`,
)}`;

export function States() {
  return (
    <div>
      <StateSection title="Files sent with a message">
        <Sent />
      </StateSection>
      <StateSection title="A picture">
        <Image />
      </StateSection>
      <StateSection title="A video">
        <Video />
      </StateSection>
      <StateSection title="As wide as its place">
        <Large />
      </StateSection>
      <StateSection title="The browser can't open it">
        <Broken />
      </StateSection>
      <StateSection title="Not there any more">
        <NotKept />
      </StateSection>
      <StateSection title="A long name">
        <div className="w-240">
          <Long />
        </div>
      </StateSection>
      <StateSection title="Much higher than wide">
        <Tall />
      </StateSection>
      <StateSection title="Without a detail">
        <MediaView kind="file" src="/demos/receipt.svg" label="notes.txt" />
      </StateSection>
    </div>
  );
}
