// Minimal ZIP writer (stored, no compression): stitch files are tiny and this keeps the studio dependency-free.

export interface ZipEntry {
  name: string;
  bytes: Uint8Array;
}

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n += 1) {
    let c = n;
    for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(bytes: Uint8Array): number {
  let c = 0xffffffff;
  for (const b of bytes) c = CRC_TABLE[(c ^ b) & 0xff]! ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

export function makeZip(entries: ZipEntry[], when = new Date()): Uint8Array {
  const enc = new TextEncoder();
  const time = (when.getHours() << 11) | (when.getMinutes() << 5) | (when.getSeconds() >> 1);
  const date = ((when.getFullYear() - 1980) << 9) | ((when.getMonth() + 1) << 5) | when.getDate();
  const files = entries.map((e) => ({ name: enc.encode(e.name), bytes: e.bytes, crc: crc32(e.bytes) }));
  const size = files.reduce((n, f) => n + 30 + 46 + 2 * f.name.length + f.bytes.length, 22);
  const out = new Uint8Array(size);
  const view = new DataView(out.buffer);
  let at = 0;
  const u16 = (v: number) => { view.setUint16(at, v, true); at += 2; };
  const u32 = (v: number) => { view.setUint32(at, v, true); at += 4; };
  const raw = (b: Uint8Array) => { out.set(b, at); at += b.length; };
  // Shared by the local and central headers: version, UTF-8 names, stored, time, date, crc, sizes, name length, no extra.
  const common = (f: (typeof files)[number]) => {
    u16(20); u16(0x0800); u16(0); u16(time); u16(date);
    u32(f.crc); u32(f.bytes.length); u32(f.bytes.length); u16(f.name.length); u16(0);
  };

  const offsets: number[] = [];
  for (const f of files) {
    offsets.push(at);
    u32(0x04034b50); common(f); raw(f.name); raw(f.bytes);
  }
  const dirStart = at;
  files.forEach((f, i) => {
    u32(0x02014b50); u16(20); common(f);
    u16(0); u16(0); u16(0); u32(0); u32(offsets[i]!); raw(f.name);
  });
  const dirSize = at - dirStart;
  u32(0x06054b50); u16(0); u16(0); u16(files.length); u16(files.length);
  u32(dirSize); u32(dirStart); u16(0);
  return out;
}
