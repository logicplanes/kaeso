import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { QRCode } from "./qr-code.js";

describe("QRCode", () => {
  it("draws the value's modules as one path inside a labelled image", () => {
    render(<QRCode value="otpauth://totp/Kaeso:owner%40example.com?secret=JBSWY3DPEHPK3PXP" label="QR code to add Kaeso to an authenticator app" />);
    const svg = screen.getByRole("img", { name: "QR code to add Kaeso to an authenticator app" });
    const [, , w, h] = (svg.getAttribute("viewBox") ?? "").split(" ").map(Number);
    expect(w).toBe(h);
    expect((w ?? 0) % 4).toBe(1);
    const d = svg.querySelector("path")?.getAttribute("d") ?? "";
    expect(d).toMatch(/^M\d+ \d+h1v1h-1z/);
    const xs = [...d.matchAll(/M(\d+) (\d+)/g)].flatMap((m) => [Number(m[1]), Number(m[2])]);
    expect(Math.min(...xs)).toBe(4);
    expect(Math.max(...xs)).toBe((w ?? 0) - 5);
  });

  it("keeps its square size when text beside it in a row needs the room", () => {
    render(
      <div style={{ display: "flex", width: 200 }}>
        <QRCode value="https://accounts.example.com/device?user_code=ABCD-EFGH" label="QR code to open the sign-in page" />
        <p>Open the page on any device and enter the code.</p>
      </div>,
    );
    expect(screen.getByRole("img", { name: "QR code to open the sign-in page" })).toHaveClass("shrink-0", "size-160");
  });

  it("spreads a value over the fewest modules it fits in, so each is as large as it can be", () => {
    render(
      <QRCode
        value="otpauth://totp/Kaeso:owner%40example.com?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=Kaeso"
        label="QR code to add Kaeso to an authenticator app"
      />,
    );
    expect(screen.getByRole("img")).toHaveAttribute("viewBox", "0 0 45 45");
  });

  it("keeps the code's place while its value is loading, without an image that says nothing", () => {
    const { container, rerender } = render(<QRCode label="QR code to open the sign-in page" />);
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    expect(container.firstElementChild).toHaveClass("shrink-0", "size-160");
    rerender(<QRCode value="https://accounts.example.com/device" label="QR code to open the sign-in page" />);
    expect(screen.getByRole("img", { name: "QR code to open the sign-in page" })).toBeInTheDocument();
  });

  it("puts the way to a new code where one that no longer works stood", () => {
    const code = (over: boolean) => (
      <QRCode
        value="https://accounts.example.com/device?user_code=ABCD-EFGH"
        label="QR code to open the sign-in page"
        expired={over && <button type="button">Get a new code</button>}
      />
    );
    const { container, rerender } = render(code(false));
    expect(screen.getByRole("img")).toBeInTheDocument();
    rerender(code(true));
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    expect(container.querySelector("svg")).toBeNull();
    expect(screen.getByRole("button", { name: "Get a new code" }).parentElement).toHaveClass("shrink-0", "size-160");
  });
});
