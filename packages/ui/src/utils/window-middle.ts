/** The room over a dialog that opens in the middle of the window (`dialog-middle`); one at a phone's foot has none. */
export const roomOver = (box: HTMLElement) => {
  const room = box.parentElement;
  return room && getComputedStyle(room, "::before").content !== "none" ? room : null;
};
// By more than a twentieth of the window people see it.
const offMiddle = (box: HTMLElement) => Math.abs(box.offsetTop + box.offsetHeight / 2 - window.innerHeight / 2) > window.innerHeight / 20;

/** Gives a dialog its place: the middle of the window, or where it stands already if that is `near` the middle. The room over it
    keeps the height it has there, so the head stays and the dialog grows downwards from then on. False for one that stands elsewhere. */
export function findPlace(box: HTMLElement, near = false): boolean {
  const room = roomOver(box);
  if (!room) return false;
  if (!near || offMiddle(box)) room.style.removeProperty("--k-head");
  room.style.setProperty("--k-head", `0 1 ${box.offsetTop - (parseFloat(getComputedStyle(room).paddingTop) || 0)}px`);
  return true;
}
