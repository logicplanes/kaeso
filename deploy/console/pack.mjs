// pack.mjs <folder>: puts a Brotli and a gzip twin beside every text file of the console's build, for the Caddyfile's
// `precompressed`, and reads each one back. pack.mjs --check <folder> only reads them.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { promisify } from "node:util";
import { brotliCompress, brotliDecompressSync, constants, gunzipSync, gzip } from "node:zlib";
import { pathToFileURL } from "node:url";

const PACKED = /\.(js|css|svg|json|txt)$/;
const TWINS = {
  ".br": {
    pack: (raw) => promisify(brotliCompress)(raw, { params: { [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_SIZE_HINT]: raw.length } }),
    unpack: brotliDecompressSync,
  },
  ".gz": { pack: (raw) => promisify(gzip)(raw, { level: 9 }), unpack: gunzipSync },
};

const filesIn = (folder) =>
  readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath, entry.name));

/** Every twin that isn't its file, packed: whoever gets it would run other code than the build's. */
export function wrongTwins(folder) {
  return filesIn(folder).filter((twin) => {
    const ending = Object.keys(TWINS).find((each) => twin.endsWith(each));
    if (!ending) return false;
    try {
      return !TWINS[ending].unpack(readFileSync(twin)).equals(readFileSync(twin.slice(0, -ending.length)));
    } catch {
      return true;
    }
  });
}

export async function pack(folder) {
  const files = filesIn(folder).filter((file) => PACKED.test(file));
  const sizes = { files: files.length, raw: 0, ".br": 0, ".gz": 0 };
  await Promise.all(
    files.map(async (file) => {
      const raw = readFileSync(file);
      sizes.raw += raw.length;
      for (const [ending, { pack: smaller }] of Object.entries(TWINS)) {
        const packed = await smaller(raw);
        // What doesn't get smaller is sent as it is.
        if (packed.length >= raw.length) continue;
        writeFileSync(file + ending, packed);
        sizes[ending] += packed.length;
      }
    }),
  );
  return sizes;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const check = process.argv[2] === "--check";
  const folder = process.argv[check ? 3 : 2];
  if (!folder) throw new Error("Say which folder: pack.mjs [--check] <folder>");
  const since = performance.now();
  const sizes = check ? undefined : await pack(folder);
  const wrong = wrongTwins(folder);
  if (wrong.length > 0) {
    console.error(`These packed files aren't what they stand for:\n${wrong.join("\n")}`);
    process.exit(1);
  }
  const kb = (bytes) => `${Math.round(bytes / 1024)} kB`;
  const seconds = ((performance.now() - since) / 1000).toFixed(1);
  if (sizes) console.log(`${sizes.files} files, ${kb(sizes.raw)}: ${kb(sizes[".br"])} with Brotli, ${kb(sizes[".gz"])} with gzip, in ${seconds} s`);
}
