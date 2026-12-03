import { nearestSwatches } from "@logicplanes/kaeso-ui/charts/swatches";

/**
 * The swatches nearest a picture's colour, nearest first: its pixels averaged, the more colourful ones counting more,
 * as a 16px drawing of it holds them. Null for a picture that doesn't load or can't be read. Loaded only for
 * organizations with project pictures.
 */
export function pictureSwatches(url: string): Promise<readonly number[] | null> {
  return new Promise((done) => {
    const img = new Image();
    img.onerror = () => done(null);
    img.onload = () => {
      const g = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
      if (!g) return done(null);
      g.canvas.width = g.canvas.height = 16;
      g.drawImage(img, 0, 0, 16, 16);
      let px: Uint8ClampedArray;
      try {
        px = g.getImageData(0, 0, 16, 16).data;
      } catch {
        // A picture from another origin taints the canvas; its project keeps the swatch of its place.
        return done(null);
      }
      let [r, gr, b, weight] = [0, 0, 0, 0];
      for (let i = 0; i + 3 < px.length; i += 4) {
        const [R = 0, G = 0, B = 0, A = 0] = px.subarray(i, i + 4);
        if (A < 128) continue;
        const w = Math.max(R, G, B) - Math.min(R, G, B) + 8;
        [r, gr, b, weight] = [r + R * w, gr + G * w, b + B * w, weight + w];
      }
      done(weight ? nearestSwatches([r / weight, gr / weight, b / weight]) : null);
    };
    img.src = url;
  });
}
