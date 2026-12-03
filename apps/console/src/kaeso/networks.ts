type Address = { bits: 32 | 128; value: bigint };

const V4_MAPPED = 0xffffn;

function v4(text: string): bigint | null {
  const parts = text.split(".");
  if (parts.length !== 4) return null;
  let value = 0n;
  for (const part of parts) {
    if (!/^(0|[1-9]\d{0,2})$/.test(part) || Number(part) > 255) return null;
    value = (value << 8n) | BigInt(part);
  }
  return value;
}

function v6(text: string): bigint | null {
  const [first = "", second, ...more] = text.split("::");
  if (more.length > 0) return null;
  const groups = (half: string): bigint[] | null => {
    if (!half) return [];
    const out: bigint[] = [];
    const parts = half.split(":");
    for (const [i, part] of parts.entries()) {
      if (i === parts.length - 1 && part.includes(".")) {
        const tail = v4(part);
        if (tail === null) return null;
        out.push(tail >> 16n, tail & 0xffffn);
      } else if (/^[0-9a-f]{1,4}$/i.test(part)) out.push(BigInt(`0x${part}`));
      else return null;
    }
    return out;
  };
  const head = groups(first);
  const tail = second === undefined ? [] : groups(second);
  if (!head || !tail) return null;
  const missing = 8 - head.length - tail.length;
  if (second === undefined ? missing !== 0 : missing < 1) return null;
  return [...head, ...Array<bigint>(missing).fill(0n), ...tail].reduce((value, group) => (value << 16n) | group, 0n);
}

export function parseAddress(text: string): Address | null {
  const plain = v4(text);
  if (plain !== null) return { bits: 32, value: plain };
  const value = v6(text);
  if (value === null) return null;
  return value >> 32n === V4_MAPPED ? { bits: 32, value: value & 0xffffffffn } : { bits: 128, value };
}

type Network = Address & { prefix: number };

export function parseNetwork(text: string): Network | null {
  const [host = "", length, ...rest] = text.trim().split("/");
  if (rest.length > 0) return null;
  const address = parseAddress(host);
  if (!address) return null;
  if (length === undefined) return { ...address, prefix: address.bits };
  if (!/^\d{1,3}$/.test(length)) return null;
  const mapped = address.bits === 32 && host.includes(":");
  const prefix = Number(length) - (mapped ? 96 : 0);
  return prefix >= 0 && prefix <= address.bits ? { ...address, prefix } : null;
}

export const networkLines = (text: string): string[] =>
  text
    .split(/[\n,]/)
    .map((line) => line.trim())
    .filter(Boolean);

function contains(network: Network, address: Address): boolean {
  if (network.bits !== address.bits) return false;
  const shift = BigInt(network.bits - network.prefix);
  return network.value >> shift === address.value >> shift;
}

export function excludes(networks: readonly string[], address: string): boolean {
  const from = parseAddress(address);
  if (!from || networks.length === 0) return false;
  return !networks.some((entry) => {
    const network = parseNetwork(entry);
    return network !== null && contains(network, from);
  });
}

export const MAX_NETWORKS = 50;
