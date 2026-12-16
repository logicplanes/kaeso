export function remember([language, theme]) {
  localStorage.setItem("kaeso:locale", language);
  localStorage.setItem("kaeso:theme", theme);
}

export function fontsLoaded() {
  return document.fonts.ready.then(() => undefined);
}

export function noSkeleton() {
  return !document.querySelector(".animate-skeleton, [aria-busy='true']");
}

export function twoFrames() {
  return new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(undefined))));
}

export function overflow() {
  return document.documentElement.scrollWidth - window.innerWidth;
}
