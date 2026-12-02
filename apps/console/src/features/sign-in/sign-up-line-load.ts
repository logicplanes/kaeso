type SignUpLine = typeof import("./sign-up-line").SignUpLine;

let line: SignUpLine | undefined;

export const loadedSignUpLine = (): SignUpLine | undefined => line;

export const loadSignUpLine = (): Promise<SignUpLine> => import("./sign-up-line").then((m) => (line = m.SignUpLine));
