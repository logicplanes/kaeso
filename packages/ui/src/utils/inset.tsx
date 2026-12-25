import { createContext, useContext, type ReactNode } from "react";

const InsetContext = createContext(false);

const StartContext = createContext(false);

/** `starts`: the content comes right under a page's title, which has the room a first section would add. */
export function InsetContent({ children, inset = true, starts = false }: { children: ReactNode; inset?: boolean | undefined; starts?: boolean | undefined }) {
  return (
    <InsetContext.Provider value={inset}>
      <StartContext.Provider value={starts}>{children}</StartContext.Provider>
    </InsetContext.Provider>
  );
}

export function useStarts(): boolean {
  return useContext(StartContext);
}

export function useInset(): boolean {
  return useContext(InsetContext);
}

const RaisedContext = createContext(false);

export function RaisedContent({ children }: { children: ReactNode }) {
  return <RaisedContext.Provider value>{children}</RaisedContext.Provider>;
}

export function useRaised(): boolean {
  return useContext(RaisedContext);
}

const GutterContext = createContext(false);

export function GutterContent({ children, padded = true }: { children: ReactNode; padded?: boolean | undefined }) {
  return <GutterContext.Provider value={padded}>{children}</GutterContext.Provider>;
}

export function useGutterPadded(): boolean {
  return useContext(GutterContext);
}
