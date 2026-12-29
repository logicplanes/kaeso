import { useEffect } from "react";
import { useRouter } from "@tanstack/react-router";
import { closeTopLayer, hasTopLayer } from "@logicplanes/kaeso-ui/utils";
import { onFirstPop } from "./first-pop";
import { useBar } from "./use-phone";

const hasWindow = () => !!document.querySelector("[data-phone-layer][data-open]:is([role=alertdialog], :has([data-dialog-frame]))");

// Back closes the window or the question on the page before it leaves the page: a window asks first when something was entered,
// and a question is answered with Cancel. On a phone,
// where back is a gesture, it closes whatever lies on the page, as in an app.
export default function BackClosesLayers() {
  const router = useRouter();
  const phone = useBar();
  useEffect(() => {
    return router.history.block({
      blockerFn: ({ action }) => {
        if (action !== "BACK" || !(phone ? hasTopLayer() : hasWindow())) return false;
        // The browser stands on the page before by now, and the router leads it back. Only then may the layer close: one
        // that stands in the address, such as a key's sheet, takes itself out of the entry it is on.
        window.addEventListener("popstate", () => setTimeout(closeTopLayer), { once: true });
        return true;
      },
      enableBeforeUnload: false,
    });
  }, [router, phone]);
  // Opened from the home screen or a link, the first page has none before it, so back would leave the console with a layer
  // still open. Once a layer opens there, the browser gets one more entry for the same page, and back from it closes the
  // layer and goes forward to it again. The router hears of none of this: it would load the page anew.
  useEffect(() => {
    if (!phone) return;
    // An entry the router didn't make has none.
    const state = () => (window.history.state ?? {}) as { __TSR_index?: number; held?: boolean };
    const first = () => !state().__TSR_index;
    let held = first() && state().held === true;
    let returning = false;
    const hold = (add: "pushState" | "replaceState") => {
      held = true;
      History.prototype[add].call(window.history, { ...state(), held }, "", window.location.href);
    };
    // While the router undoes a back that a layer refused, the browser stands on the entry before for a moment, which may be
    // the first one; the page that shows is still the one after it.
    const onFirst = () => first() && !(router.history.location.state as { __TSR_index?: number }).__TSR_index;
    // Not while the browser is on its way forward either: a new entry there takes the way from it, and the back is lost.
    const look = () => void (!held && !returning && onFirst() && hasTopLayer() && hold("pushState"));
    const layers = new MutationObserver(look);
    layers.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["data-open"] });
    look();
    const popped = onFirstPop((e) => {
      if (returning) {
        returning = false;
        held = true;
        e.stopImmediatePropagation();
        setTimeout(closeTopLayer);
        return;
      }
      const from = held;
      held = first() && state().held === true;
      if (!from || held || !first()) return;
      e.stopImmediatePropagation();
      returning = hasTopLayer();
      if (returning) return window.history.forward();
      // With nothing left to close, the person wants to leave, and the first entry would only show the same page again. Where
      // there is nothing before it, as from the home screen, they stay: then its address is the page's own.
      const { href, state: own } = router.history.location;
      History.prototype.replaceState.call(window.history, { ...own, held: false }, "", href);
      window.history.back();
    });
    const moved = router.history.subscribe(({ action }) => {
      // A page that changes its address in place writes the entry anew, once this call is over.
      if (action.type === "REPLACE" && held) setTimeout(() => first() && !state().held && hold("replaceState"));
      // A new page takes the way forward from the browser too, so nothing is waited for any more.
      if (action.type === "PUSH") held = returning = false;
    });
    return () => (layers.disconnect(), popped(), moved());
  }, [router, phone]);
  return null;
}
