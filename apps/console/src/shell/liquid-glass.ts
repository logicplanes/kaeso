/**
 * Earlier apps for Mac have a third look for the sidebar, Liquid Glass, which no page offers any more. One that shows it, now
 * or once Reduce Transparency no longer hides it, is asked once for the translucent look, and keeps that. In a file of its own,
 * because every page's first load has it, and little else of the apps' (desktop.ts).
 */
export function leaveLiquidGlass() {
  const ask = () => {
    const shell = window.kaesoShell;
    if (shell?.appearance?.sidebar !== "glass") return;
    window.removeEventListener("kaeso:shell", ask);
    shell.post({ type: "appearance", sidebar: "translucent" });
  };
  window.addEventListener("kaeso:shell", ask);
  ask();
}
