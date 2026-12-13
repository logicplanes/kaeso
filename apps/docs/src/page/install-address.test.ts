import { afterEach, describe, expect, it, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import type { Block } from "~/markdown/ast";
import {
  ADDRESS_STORAGE_KEY,
  forgetInstallAddress,
  parseAddress,
  setInstallAddress,
  useInstallAddress,
  usesAddress,
  withAddress,
  withAddressIn,
} from "./install-address";

const acme = { origin: "https://ai.acme.example", host: "ai.acme.example", hostname: "ai.acme.example" };
const local = { origin: "http://localhost:8080", host: "localhost:8080", hostname: "localhost" };

afterEach(() => {
  localStorage.clear();
  forgetInstallAddress();
  vi.restoreAllMocks();
});

describe("the address a reader types", () => {
  it("is a host, served over HTTPS, or an origin; a path is dropped", () => {
    expect(parseAddress(" ai.acme.example ")).toEqual(acme);
    expect(parseAddress("https://ai.acme.example/v1/responses")).toEqual(acme);
    expect(parseAddress("http://localhost:8080")).toEqual(local);
    expect(parseAddress("AI.Acme.Example")).toEqual(acme);
  });

  it("is refused when it isn't a web address, carries a password, or is the example itself", () => {
    for (const text of ["", "   ", "two words", "ftp://ai.acme.example", "https://user:secret@ai.acme.example", "https://", "kaeso.example.com", "http://["])
      expect(parseAddress(text)).toBeNull();
  });
});

describe("an example", () => {
  it("takes the reader's address wherever it names kaeso.example.com", () => {
    expect(withAddressIn("curl https://kaeso.example.com/v1/responses", acme)).toBe("curl https://ai.acme.example/v1/responses");
    expect(withAddressIn("curl https://kaeso.example.com/v1/responses", local)).toBe("curl http://localhost:8080/v1/responses");
    expect(withAddressIn("wss://kaeso.example.com/v1/realtime", acme)).toBe("wss://ai.acme.example/v1/realtime");
    expect(withAddressIn("wss://kaeso.example.com/v1/realtime", local)).toBe("ws://localhost:8080/v1/realtime");
  });

  it("gives a kaeso command the reader's port, every other bare host the name alone, and leaves an example's own port", () => {
    expect(withAddressIn("fly certs add kaeso.example.com --app edge", local)).toBe("fly certs add localhost --app edge");
    expect(withAddressIn("ssh kaeso@kaeso.example.com sudo cat /opt/kaeso/master-keys", local)).toBe("ssh kaeso@localhost sudo cat /opt/kaeso/master-keys");
    expect(withAddressIn("kaeso.example.com", local)).toBe("localhost");
    expect(withAddressIn("kaeso --version\nkaeso login kaeso.example.com", local)).toBe("kaeso --version\nkaeso login localhost:8080");
    expect(withAddressIn("kaeso login kaeso.example.com --device", local)).toBe("kaeso login localhost:8080 --device");
    expect(withAddressIn("kaeso whoami --instance kaeso.example.com", local)).toBe("kaeso whoami --instance localhost:8080");
    expect(withAddressIn("KAESO_DOMAIN=kaeso.example.com", local)).toBe("KAESO_DOMAIN=localhost");
    expect(withAddressIn("sh -s -- --domain kaeso.example.com", local)).toBe("sh -s -- --domain localhost");
    expect(withAddressIn("--parameter-overrides Domain=kaeso.example.com KeyName=my-key", local)).toBe("--parameter-overrides Domain=localhost KeyName=my-key");
    expect(withAddressIn("openssl s_client -connect kaeso.example.com:443", local)).toBe("openssl s_client -connect localhost:443");
    expect(withAddressIn("https://kaeso.example.com:8443/health", local)).toBe("http://localhost:8443/health");
    expect(withAddressIn("wss://kaeso.example.com:8443/v1/realtime", acme)).toBe("wss://ai.acme.example:8443/v1/realtime");
  });

  it("keeps other hosts, an email address and a longer name as they are", () => {
    for (const text of ["https://idp.example.com/login", "owner@kaeso.example.com.example", "https://my-kaeso.example.com", "https://kaeso.example.community"])
      expect(withAddressIn(text, acme)).toBe(text);
  });
});

describe("a page", () => {
  const blocks: Block[] = [
    { t: "heading", level: 2, id: "call-kaeso-example-com", c: [{ t: "text", v: "Call kaeso.example.com" }] },
    {
      t: "paragraph",
      c: [
        { t: "text", v: "Open kaeso.example.com: " },
        { t: "strong", c: [{ t: "code", v: "https://kaeso.example.com/v1" }] },
      ],
    },
    { t: "code", lang: "bash", code: "curl https://kaeso.example.com/health" },
    {
      t: "codegroup",
      tabs: [
        { label: "curl", lang: "bash", code: "curl https://kaeso.example.com/v1/models" },
        { label: "Python", lang: "python", code: 'base_url="https://kaeso.example.com/v1"' },
      ],
    },
    { t: "list", ordered: false, start: 1, items: [{ c: [{ t: "paragraph", c: [{ t: "code", v: "kaeso.example.com" }] }] }] },
    { t: "callout", kind: "note", c: [{ t: "paragraph", c: [{ t: "code", v: "kaeso.example.com" }] }] },
    { t: "quote", c: [{ t: "paragraph", c: [{ t: "code", v: "kaeso.example.com" }] }] },
    { t: "table", align: ["start"], head: [[{ t: "code", v: "kaeso.example.com" }]], rows: [[[{ t: "code", v: "https://kaeso.example.com" }]]] },
    { t: "rule" },
  ];

  it("shows the reader's address in everything they copy, and keeps its headings and its prose", () => {
    const changed = JSON.stringify(withAddress(blocks, acme));
    expect(changed.match(/ai\.acme\.example/g)).toHaveLength(9);
    expect(changed.match(/kaeso\.example\.com/g)).toEqual(["kaeso.example.com", "kaeso.example.com"]);
    expect(changed).toContain('"id":"call-kaeso-example-com"');
    expect(changed).toContain("Open kaeso.example.com: ");
  });

  it("offers the address only when an example of it names Kaeso's", () => {
    expect(usesAddress(blocks)).toBe(true);
    expect(usesAddress([...blocks.slice(0, 1), { t: "code", lang: "bash", code: "kaeso up" }])).toBe(false);
  });
});

describe("the reader's address", () => {
  it("is the example until they set one, stays in the browser, and goes when they take the example back", () => {
    const { result } = renderHook(() => useInstallAddress());
    expect(result.current).toBeNull();
    act(() => setInstallAddress(local));
    expect(result.current).toEqual(local);
    expect(localStorage.getItem(ADDRESS_STORAGE_KEY)).toBe("http://localhost:8080");
    forgetInstallAddress();
    expect(renderHook(() => useInstallAddress()).result.current).toEqual(local);
    act(() => setInstallAddress(null));
    expect(result.current).toBeNull();
    expect(localStorage.getItem(ADDRESS_STORAGE_KEY)).toBeNull();
  });

  it("lasts for the visit when the browser keeps nothing", () => {
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("denied");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("denied");
    });
    const { result } = renderHook(() => useInstallAddress());
    expect(result.current).toBeNull();
    act(() => setInstallAddress(acme));
    expect(result.current).toEqual(acme);
  });
});
