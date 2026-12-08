import { createPrivateKey, createPublicKey, generateKeyPairSync, sign, verify } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

export const KEYS_FILE = fileURLToPath(new URL("../crates/kaeso-update/data/release-keys.txt", import.meta.url));
export const SECRET = "KAESO_RELEASE_SIGNING_KEYS";

const ALGORITHMS = {
  ed25519: { type: "ed25519", publicKeyBytes: 32 },
  "ml-dsa-87": { type: "ml-dsa-87", publicKeyBytes: 2592 },
};
const ID = /^[^,\s=:]+$/;
const PEM = /-----BEGIN PRIVATE KEY-----[\s\S]+?-----END PRIVATE KEY-----/g;

// The raw key the key lists hold is the end of the SubjectPublicKeyInfo, whose prefix is fixed per algorithm.
export function rawPublicKey(key, algorithm) {
  const der = (key.type === "public" ? key : createPublicKey(key)).export({ format: "der", type: "spki" });
  return der.subarray(der.length - ALGORITHMS[algorithm].publicKeyBytes).toString("base64");
}

function algorithmOf(key) {
  const name = Object.keys(ALGORITHMS).find((a) => ALGORITHMS[a].type === key.asymmetricKeyType);
  if (!name) throw new Error(`a signing key is ${key.asymmetricKeyType}; release keys are ed25519 or ml-dsa-87`);
  return name;
}

export function parseKeys(text) {
  return text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
    .map((line) => {
      const parts = line.split(":");
      const [id, algorithm, key] = parts.length === 2 ? [parts[0], "ed25519", parts[1]] : parts;
      if (parts.length > 3 || !ID.test(id ?? "") || !ALGORITHMS[algorithm])
        throw new Error(`${line} is not <key id>:<base64 key> or <key id>:ml-dsa-87:<base64 key>`);
      if (Buffer.from(key, "base64").length !== ALGORITHMS[algorithm].publicKeyBytes) throw new Error(`the key ${id} is not a base64 ${algorithm} public key`);
      return { id, algorithm, key };
    });
}

export function privateKeys(pems) {
  return (pems.match(PEM) ?? []).map((pem) => {
    const key = createPrivateKey(pem);
    const algorithm = algorithmOf(key);
    return { key, algorithm, public: rawPublicKey(key, algorithm) };
  });
}

// Signs with the private key of every listed key, so a release can't go out without a signature that updaters which trust the list require.
export function signatureLine(body, keys, secrets) {
  return keys
    .map(({ id, algorithm, key }) => {
      const secret = secrets.find((s) => s.algorithm === algorithm && s.public === key);
      if (!secret) throw new Error(`${SECRET} holds no private key for ${id}:${algorithm}`);
      return `${algorithm}=${id}:${sign(null, body, secret.key).toString("base64")}`;
    })
    .join(", ");
}

function publicKeyOf({ algorithm, key }) {
  const raw = Buffer.from(key, "base64");
  if (algorithm === "ed25519") return createPublicKey({ key: { kty: "OKP", crv: "Ed25519", x: raw.toString("base64url") }, format: "jwk" });
  return createPublicKey({ key: { kty: "AKP", alg: "ML-DSA-87", pub: raw.toString("base64url") }, format: "jwk" });
}

// The same rule as kaeso_crypto::signature::verify: every listed key needs a signature of its id and algorithm that it verifies.
export function verifyLine(body, line, keys, name = "release.json") {
  const signatures = line
    .split(",")
    .map((part) => part.trim().match(/^([a-z0-9-]+)=([^:]+):([A-Za-z0-9+/=]+)$/))
    .filter(Boolean)
    .map(([, algorithm, id, sig]) => ({ algorithm, id, sig: Buffer.from(sig, "base64") }));
  for (const key of keys) {
    const theirs = signatures.filter((s) => s.id === key.id && s.algorithm === key.algorithm);
    if (!theirs.length) throw new Error(`${name}.sig lacks the ${key.algorithm} signature of ${key.id}`);
    const publicKey = publicKeyOf(key);
    if (!theirs.every((s) => verify(null, body, publicKey, s.sig))) throw new Error(`the ${key.algorithm} signature of ${key.id} does not match ${name}`);
  }
}

export function generate(id, algorithms) {
  if (!ID.test(id)) throw new Error(`${id} is not a key id: no commas, spaces, = or :`);
  const made = algorithms.map((algorithm) => {
    if (!ALGORITHMS[algorithm]) throw new Error(`${algorithm} is not ed25519 or ml-dsa-87`);
    const { publicKey, privateKey } = generateKeyPairSync(ALGORITHMS[algorithm].type);
    const raw = rawPublicKey(publicKey, algorithm);
    return {
      line: algorithm === "ed25519" ? `${id}:${raw}` : `${id}:${algorithm}:${raw}`,
      pem: privateKey.export({ format: "pem", type: "pkcs8" }).toString(),
    };
  });
  return { publicLines: made.map((m) => m.line), privatePem: made.map((m) => m.pem).join("") };
}

function main([command, ...args]) {
  if (command === "keygen") {
    const [id, out, ...algorithms] = args;
    if (!id || !out) throw new Error("usage: release-signature.mjs keygen <key id> <private key file> [ed25519] [ml-dsa-87]");
    if (existsSync(out)) throw new Error(`${out} exists; choose a new file`);
    const { publicLines, privatePem } = generate(id, algorithms.length ? algorithms : ["ed25519", "ml-dsa-87"]);
    writeFileSync(out, privatePem, { mode: 0o600, flag: "wx" });
    process.stdout.write(`${publicLines.join("\n")}\n`);
    return;
  }
  const [manifest] = args;
  if (!["sign", "verify"].includes(command) || !manifest) throw new Error("usage: release-signature.mjs sign|verify <release.json or kaeso-checksums.txt>");
  const name = basename(manifest);
  const keys = parseKeys(readFileSync(KEYS_FILE, "utf8"));
  if (!keys.length) {
    process.stdout.write(`No release keys are built in, so ${name} goes out without ${name}.sig.\n`);
    return;
  }
  const body = readFileSync(manifest);
  if (command === "sign") {
    const secrets = privateKeys(process.env[SECRET] ?? "");
    if (!secrets.length) throw new Error(`set ${SECRET} in the release environment to the PEM private keys of ${KEYS_FILE}`);
    writeFileSync(`${manifest}.sig`, `${signatureLine(body, keys, secrets)}\n`);
  }
  verifyLine(body, readFileSync(`${manifest}.sig`, "utf8"), keys, name);
  process.stdout.write(`${name}.sig verifies with ${keys.map((k) => `${k.id}:${k.algorithm}`).join(", ")}.\n`);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`release-signature: ${error.message}\n`);
    process.exit(1);
  }
}
