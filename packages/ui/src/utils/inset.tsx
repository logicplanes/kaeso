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

const DialogContext = createContext(false);

/** `dialog`: it is what a dialog holds, not a card on the page. */
export function RaisedContent({ children, dialog = false }: { children: ReactNode; dialog?: boolean | undefined }) {
  return (
    <RaisedContext.Provider value>
      <DialogContext.Provider value={dialog}>
        <PlateContent on={false}>{children}</PlateContent>
      </DialogContext.Provider>
    </RaisedContext.Provider>
  );
}

export function useInDialog(): boolean {
  return useContext(DialogContext);
}

export function useRaised(): boolean {
  return useContext(RaisedContext);
}

const SurfaceContext = createContext(false);

/** A settings group: cards to choose from in it share its plate. A layer opened from there has none to share. */
export function SurfaceContent({ children }: { children: ReactNode }) {
  return <SurfaceContext.Provider value>{children}</SurfaceContext.Provider>;
}

export function useGroupSurface(): boolean {
  return useContext(SurfaceContext);
}

const PlateContext = createContext(false);

/** What stands in here lies on a soft fill already, so code in it draws no second one. `on={false}`: a layer of its own, opened from there. */
export function PlateContent({ children, on = true }: { children: ReactNode; on?: boolean | undefined }) {
  const drawn = <PlateContext.Provider value={on}>{children}</PlateContext.Provider>;
  return on ? drawn : <SurfaceContext.Provider value={false}>{drawn}</SurfaceContext.Provider>;
}

export function useOnPlate(): boolean {
  return useContext(PlateContext);
}

const GutterContext = createContext(false);

export function GutterContent({ children, padded = true }: { children: ReactNode; padded?: boolean | undefined }) {
  return <GutterContext.Provider value={padded}>{children}</GutterContext.Provider>;
}

export function useGutterPadded(): boolean {
  return useContext(GutterContext);
}
