/** The room over a dialog that opens in the middle of the window (`dialog-middle`); one at a phone's foot has none. */
export const roomOver = (box: HTMLElement) => {
  const room = box.parentElement;
  return room && getComputedStyle(room, "::before").content !== "none" ? room : null;
};

/** Puts a dialog into the middle of the window. The room over it keeps the height it has there, so the head stays and the dialog
    grows downwards from then on. False for one that stands elsewhere. */
export function toMiddle(box: HTMLElement): boolean {
  const room = roomOver(box);
  if (!room) return false;
  room.style.removeProperty("--k-head");
  room.style.setProperty("--k-head", `0 1 ${box.offsetTop - (parseFloat(getComputedStyle(room).paddingTop) || 0)}px`);
  return true;
}
