/**
 * For the dark picture of a pair whose light one stands before it: once the dark one has loaded, the light one loads as well.
 * Paper is light, and Safari prints nothing where the screen never showed the picture. In light the dark one never loads, so neither does more.
 */
export function lightToo(dark: HTMLImageElement | null) {
  const light = dark?.previousElementSibling;
  if (dark?.complete && dark.naturalWidth > 0 && light instanceof HTMLImageElement) light.loading = "eager";
}
