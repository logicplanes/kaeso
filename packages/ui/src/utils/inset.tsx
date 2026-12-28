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

// 1: on a raised surface. 2: in a dialog.
const RaisedContext = createContext(0);

/** `dialog`: it is what a dialog holds, not a card on the page. */
export function RaisedContent({ children, dialog = false }: { children: ReactNode; dialog?: boolean | undefined }) {
  return (
    <RaisedContext.Provider value={dialog ? 2 : 1}>
      <PlateContext.Provider value={0}>{children}</PlateContext.Provider>
    </RaisedContext.Provider>
  );
}

export function useInDialog(): boolean {
  return useContext(RaisedContext) > 1;
}

export function useRaised(): boolean {
  return useContext(RaisedContext) > 0;
}

// 1: on a soft fill. 2: in a settings group.
const PlateContext = createContext(0);

export function useGroupSurface(): boolean {
  return useContext(PlateContext) > 1;
}

/**
 * What stands in here lies on a soft fill already, so code in it draws no second one. `on={false}`: a layer of its own, opened from there.
 * `group`: it is a settings group, whose plate the cards to choose from in it share.
 */
export function PlateContent({ children, on = true, group }: { children: ReactNode; on?: boolean | undefined; group?: boolean | undefined }) {
  const around = useContext(PlateContext);
  return <PlateContext.Provider value={on ? around | (group ? 2 : 1) : 0}>{children}</PlateContext.Provider>;
}

export function useOnPlate(): boolean {
  return useContext(PlateContext) % 2 === 1;
}

const GutterContext = createContext(false);

export function GutterContent({ children, padded = true }: { children: ReactNode; padded?: boolean | undefined }) {
  return <GutterContext.Provider value={padded}>{children}</GutterContext.Provider>;
}

export function useGutterPadded(): boolean {
  return useContext(GutterContext);
}
