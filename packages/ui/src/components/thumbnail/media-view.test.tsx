import { createRef } from "react";
import { hydrateRoot } from "react-dom/client";
import { renderToString } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { LocaleProvider } from "../../i18n/index.js";
import { de } from "../../../test/messages.js";
import { MediaView } from "./media-view.js";

const PNG = "data:image/png;base64,iVBOR";

/** jsdom loads no pictures, so a test says how large one is. */
function sized(img: HTMLElement, width: number, height: number) {
  Object.defineProperties(img, { naturalWidth: { value: width }, naturalHeight: { value: height } });
}

describe("MediaView", () => {
  it("shows a picture with its name, what it is and a download under the name given", () => {
    const ref = createRef<HTMLElement>();
    render(<MediaView ref={ref} src={PNG} label="Image" detail="PNG, 1,024 × 768, 1.2 MB" filename="image-1.png" className="mt-8" />);
    expect(ref.current?.tagName).toBe("FIGURE");
    expect(ref.current).toHaveClass("mt-8", "max-w-240");
    expect(screen.getByRole("img", { name: "Image" })).toHaveAttribute("src", PNG);
    expect(screen.getByText("PNG, 1,024 × 768, 1.2 MB")).toBeInTheDocument();
    const download = screen.getByRole("link", { name: "Download Image" });
    expect(download).toHaveAttribute("href", PNG);
    expect(download).toHaveAttribute("download", "image-1.png");
  });

  it("opens the picture in a window with its download, and gives the focus back", async () => {
    const user = userEvent.setup();
    render(<MediaView src={PNG} download="blob:kaeso/9" label="Image 1" alt="A receipt" detail="PNG, 48.0 KB" filename="image-1.png" />);
    const open = screen.getByRole("button", { name: "View larger: A receipt" });
    expect(open).toHaveAttribute("aria-haspopup", "dialog");
    sized(within(open).getByRole("img"), 1200, 900);
    await user.click(open);
    const window = await screen.findByRole("dialog", { name: "Image 1" });
    expect(window).toHaveAccessibleDescription("PNG, 48.0 KB");
    const picture = within(window).getByRole("img", { name: "A receipt" });
    expect(picture).toHaveClass("max-w-full", "picture-limits");
    await waitFor(() => expect(picture).toHaveFocus());
    const download = within(window).getByRole("link", { name: "Download" });
    expect(download).toHaveAttribute("href", "blob:kaeso/9");
    expect(download).toHaveAttribute("download", "image-1.png");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(open).toHaveFocus();
  });

  it("opens a picture much higher than wide at its full width, to be scrolled", async () => {
    render(<MediaView src={PNG} label="Page" />);
    const open = screen.getByRole("button", { name: "View larger: Page" });
    sized(within(open).getByRole("img"), 1080, 5200);
    await userEvent.click(open);
    expect(within(await screen.findByRole("dialog")).getByRole("img")).not.toHaveClass("picture-limits");
  });

  it("plays audio and video in the browser's player, named for assistive technology", () => {
    const { container, rerender } = render(<MediaView kind="audio" src="blob:kaeso/1" label="Audio" detail="MP3, 48.0 KB" />);
    const audio = container.querySelector("audio");
    expect(audio).toHaveAttribute("src", "blob:kaeso/1");
    expect(audio).toHaveAttribute("controls");
    expect(audio).toHaveAttribute("aria-label", "Audio");
    expect(screen.queryByRole("button")).toBeNull();
    rerender(<MediaView kind="video" src="blob:kaeso/2" label="Video" />);
    const video = container.querySelector("video");
    expect(video).toHaveAttribute("src", "blob:kaeso/2");
    expect(video).toHaveAttribute("controls");
    expect(screen.getByRole("link", { name: "Download Video" })).toHaveAttribute("download", "");
  });

  it("shows a file by its name, with a download where there is one", () => {
    const { container, rerender } = render(<MediaView kind="file" src="blob:kaeso/3" label="invoice.pdf" detail="PDF, 90.0 KB" filename="invoice.pdf" />);
    expect(container.querySelector("img, audio, video, button")).toBeNull();
    expect(screen.getByRole("figure")).toHaveTextContent("invoice.pdfPDF, 90.0 KB");
    expect(screen.getByRole("link", { name: "Download invoice.pdf" })).toHaveAttribute("href", "blob:kaeso/3");
    rerender(<MediaView kind="image" label="Image" detail="PNG, 2.3 MB, not kept" />);
    expect(screen.getByRole("figure")).toHaveTextContent("ImagePNG, 2.3 MB, not kept");
    expect(container.querySelector("img, button, a")).toBeNull();
  });

  it("says so when the browser can't show or play a file, keeps its download, and tries another address", () => {
    const { container, rerender } = render(<MediaView src={PNG} label="Image" detail="PNG, 37 B" />);
    fireEvent.error(screen.getByRole("img", { name: "Image" }));
    expect(screen.getByText("PNG, 37 B · Can't be opened here")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Download Image" })).toHaveAttribute("href", PNG);
    expect(screen.queryByRole("button")).toBeNull();
    rerender(<MediaView kind="video" src="blob:kaeso/4" label="Clip" />);
    const video = container.querySelector("video");
    expect(video).not.toBeNull();
    fireEvent.error(video as HTMLVideoElement);
    expect(container.querySelector("video")).toBeNull();
    expect(screen.getByText("Can't be opened here")).toBeInTheDocument();
  });

  it("knows of a picture that failed before the page came alive", async () => {
    const view = <MediaView src={PNG} label="Image" />;
    const host = document.createElement("div");
    host.innerHTML = renderToString(view);
    document.body.append(host);
    vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(true);
    const root = await act(async () => hydrateRoot(host, view));
    expect(host).toHaveTextContent("Can't be opened here");
    act(() => root.unmount());
    host.remove();
    vi.restoreAllMocks();
  });

  it("speaks the provider's language", () => {
    render(
      <LocaleProvider locale="de" messages={de}>
        <MediaView src={PNG} label="Bild" detail="PNG" />
      </LocaleProvider>,
    );
    expect(screen.getByRole("link", { name: "Bild herunterladen" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Größer ansehen: Bild" })).toBeInTheDocument();
  });
});
