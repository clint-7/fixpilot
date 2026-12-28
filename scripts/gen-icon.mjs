// Generates the FixPilot app icon as a 1024x1024 PNG without external dependencies.
// Run: node scripts/gen-icon.mjs app-icon.png
import fs from "node:fs";
import zlib from "node:zlib";

const SIZE = 1024;
const out = process.argv[2] || "app-icon.png";
const px = Buffer.alloc(SIZE * SIZE * 3);

const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
const mix = (a, b, t) => a + (b - a) * clamp(t, 0, 1);
const smooth = (edge0, edge1, x) => {
  const t = clamp((x - edge0) / (edge1 - edge0), 0, 1);
  return t * t * (3 - 2 * t);
};
const distSeg = (px_, py_, ax, ay, bx, by) => {
  const vx = bx - ax, vy = by - ay;
  const wx = px_ - ax, wy = py_ - ay;
  const t = clamp((wx * vx + wy * vy) / (vx * vx + vy * vy), 0, 1);
  return Math.hypot(px_ - (ax + vx * t), py_ - (ay + vy * t));
};

const pts = [
  [150, 540], [330, 540], [420, 360], [530, 730], [625, 450], [700, 540], [874, 540],
];
const radius = 200;

for (let y = 0; y < SIZE; y++) {
  for (let x = 0; x < SIZE; x++) {
    // Rounded square mask (distance to inner rect).
    const qx = Math.max(Math.abs(x - SIZE / 2) - (SIZE / 2 - 24 - radius), 0);
    const qy = Math.max(Math.abs(y - SIZE / 2) - (SIZE / 2 - 24 - radius), 0);
    const d = Math.hypot(qx, qy) - radius;
    const alpha = 1 - smooth(-1.5, 1.5, d);

    // Background gradient: deep navy to teal.
    const t = (x * 0.45 + y * 0.55) / SIZE;
    let r = mix(11, 13, t), g = mix(18, 116, t), b = mix(32, 144, t);

    // Soft highlight in the top-left corner.
    const glow = Math.exp(-((x - 220) ** 2 + (y - 180) ** 2) / (2 * 230 ** 2)) * 0.22;
    r = mix(r, 56, glow); g = mix(g, 189, glow); b = mix(b, 248, glow);

    // Pulse line.
    let lineDist = Infinity;
    for (let i = 0; i < pts.length - 1; i++) {
      lineDist = Math.min(lineDist, distSeg(x, y, pts[i][0], pts[i][1], pts[i + 1][0], pts[i + 1][1]));
    }
    const line = 1 - smooth(30, 34, lineDist);
    r = mix(r, 248, line); g = mix(g, 250, line); b = mix(b, 252, line);

    // Accent dot after the pulse.
    const dot = 1 - smooth(44, 48, Math.hypot(x - 795, y - 400));
    r = mix(r, 56, dot); g = mix(g, 189, dot); b = mix(b, 248, dot);

    // Apply rounded-square alpha over transparent background (keep transparent pixels teal-dark to avoid halos).
    const i = (y * SIZE + x) * 3;
    px[i] = Math.round(mix(11, r, alpha));
    px[i + 1] = Math.round(mix(18, g, alpha));
    px[i + 2] = Math.round(mix(32, b, alpha));
  }
}

// Encode as RGB PNG.
const table = new Uint32Array(256);
for (let n = 0; n < 256; n++) {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  table[n] = c >>> 0;
}
const crc32 = (buf) => {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = table[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
};
const chunk = (type, data) => {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([len, body, crc]);
};
const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(SIZE, 0);
ihdr.writeUInt32BE(SIZE, 4);
ihdr[8] = 8; // bit depth
ihdr[9] = 2; // color type RGB
const raw = Buffer.alloc((SIZE * 3 + 1) * SIZE);
for (let y = 0; y < SIZE; y++) {
  raw[y * (SIZE * 3 + 1)] = 0;
  px.copy(raw, y * (SIZE * 3 + 1) + 1, y * SIZE * 3, (y + 1) * SIZE * 3);
}
const png = Buffer.concat([
  Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
  chunk("IHDR", ihdr),
  chunk("IDAT", zlib.deflateSync(raw, { level: 9 })),
  chunk("IEND", Buffer.alloc(0)),
]);
fs.writeFileSync(out, png);
console.log(`Wrote ${out} (${png.length} bytes)`);
