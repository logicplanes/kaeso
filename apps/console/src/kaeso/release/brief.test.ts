import { describe, expect, it } from "vitest";
import { brief, firstSentence } from "./brief";

const NOTES = `You can run a Kaeso of your own. Updating to 40.5.0 is worth it.

### Highlights

- **Your own Kaeso, set up in the app.** Choose to run Kaeso on your computer and press **Set Up**. The app downloads it. [#1](https://github.com/logicplanes/kaeso/pull/1)
- **And run from there.** The app shows whether each one runs, also those made with \`kaeso up\`.
- **For scripts:** see [the guide](https://docs.kaeso.app/cli), which
  names each command. It is short.
- **A fourth.** Not shown.

### Fixed

- A plain line.
`;

describe("firstSentence", () => {
  it("ends at the first full stop before a capital, and keeps whole what has none or runs over several lines", () => {
    expect(firstSentence("The disk is full. Free some space.")).toBe("The disk is full.");
    expect(firstSentence("exit status 1")).toBe("exit status 1");
    expect(firstSentence("exit status 1\nno such file")).toBe("exit status 1\nno such file");
  });
});

describe("brief", () => {
  it("takes the first paragraph and the first highlights, each with its first sentence, without links and marks", () => {
    expect(brief(NOTES)).toEqual({
      lead: "You can run a Kaeso of your own. Updating to 40.5.0 is worth it.",
      points: [
        { title: "Your own Kaeso, set up in the app", text: "Choose to run Kaeso on your computer and press Set Up." },
        { title: "And run from there", text: "The app shows whether each one runs, also those made with kaeso up." },
        { title: "For scripts", text: "see the guide, which names each command." },
      ],
    });
    expect(brief(NOTES, 1).points).toHaveLength(1);
  });

  it("takes the first lines where nothing has a title, and doesn't end a sentence inside a version", () => {
    expect(brief("### Fixed\n\n- Going back to 0.11.9 needs a backup. Make one.\n- Two.\n")).toEqual({
      lead: "",
      points: [
        { title: "", text: "Going back to 0.11.9 needs a backup." },
        { title: "", text: "Two." },
      ],
    });
  });

  it("ends a Chinese sentence without a space, and has nothing to say of empty notes", () => {
    expect(brief("- **更快。** 登录页更快打开。首页随后加载。").points).toEqual([{ title: "更快。", text: "登录页更快打开。" }]);
    expect(brief(" \n")).toEqual({ lead: "", points: [] });
    expect(brief("One paragraph alone.\n\nAnother.")).toEqual({ lead: "One paragraph alone.", points: [] });
  });
});
