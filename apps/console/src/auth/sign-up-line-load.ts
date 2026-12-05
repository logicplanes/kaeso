type SignUpLine = typeof import("~/features/sign-in/sign-up-line").SignUpLine;

let line: SignUpLine | undefined;

export const loadedSignUpLine = (): SignUpLine | undefined => line;

export const loadSignUpLine = (): Promise<SignUpLine> => import("~/features/sign-in/sign-up-line").then((m) => (line = m.SignUpLine));
