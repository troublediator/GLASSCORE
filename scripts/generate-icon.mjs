import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "src-tauri", "icons");
fs.mkdirSync(root, { recursive: true });

function crc32(buffer) {
  let crc = ~0;
  for (const byte of buffer) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) {
      crc = (crc >>> 1) ^ (0xedb88320 & -(crc & 1));
    }
  }
  return ~crc >>> 0;
}

function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

function rounded(px, py, half, radius) {
  const x = Math.abs(px) - (half - radius);
  const y = Math.abs(py) - (half - radius);
  return Math.min(Math.max(x, y), 0) + Math.hypot(Math.max(x, 0), Math.max(y, 0)) - radius;
}

function mix(a, b, t) {
  return a + (b - a) * t;
}

function paint(x, y, size) {
  const px = x + 0.5 - size / 2;
  const py = y + 0.5 - size / 2;
  const half = size * 0.42;
  const radius = size * 0.16;
  const dist = rounded(px, py, half, radius);
  const coverage = Math.max(0, Math.min(1, 0.8 - dist));
  if (coverage <= 0) return [0, 0, 0, 0];
  const nx = px / half;
  const ny = py / half;
  const sheen = Math.max(0, 1 - Math.hypot(nx - 0.15, ny + 0.55) * 1.4);
  let r = mix(16, 186, sheen * 0.35);
  let g = mix(22, 206, sheen * 0.35);
  let b = mix(36, 255, sheen * 0.45);
  const ring = Math.abs(Math.hypot(nx, ny) - 0.46);
  if (ring < 0.045) {
    const glow = 1 - ring / 0.045;
    r = mix(r, 183, glow);
    g = mix(g, 205, glow);
    b = mix(b, 255, glow);
  }
  const core = Math.hypot(nx, ny + 0.02);
  if (core < 0.12) {
    const glow = 1 - core / 0.12;
    r = mix(r, 244, glow);
    g = mix(g, 248, glow);
    b = mix(b, 255, glow);
  }
  return [r, g, b, Math.round(255 * coverage)];
}

function png(size) {
  const stride = size * 4 + 1;
  const raw = Buffer.alloc(stride * size);
  for (let y = 0; y < size; y += 1) {
    const row = y * stride;
    raw[row] = 0;
    for (let x = 0; x < size; x += 1) {
      const [r, g, b, a] = paint(x, y, size);
      const index = row + 1 + x * 4;
      raw[index] = r;
      raw[index + 1] = g;
      raw[index + 2] = b;
      raw[index + 3] = a;
    }
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", zlib.deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function ico(images) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(images.length, 4);
  let offset = 6 + images.length * 16;
  const entries = images.map((image) => {
    const entry = Buffer.alloc(16);
    const dim = image.size >= 256 ? 0 : image.size;
    entry.writeUInt8(dim, 0);
    entry.writeUInt8(dim, 1);
    entry.writeUInt16LE(1, 4);
    entry.writeUInt16LE(32, 6);
    entry.writeUInt32LE(image.png.length, 8);
    entry.writeUInt32LE(offset, 12);
    offset += image.png.length;
    return entry;
  });
  return Buffer.concat([header, ...entries, ...images.map((image) => image.png)]);
}

const sizes = [32, 44, 48, 64, 128, 150, 256, 310, 512, 1024];
const images = new Map(sizes.map((size) => [size, png(size)]));
fs.writeFileSync(path.join(root, "source.png"), images.get(1024));
fs.writeFileSync(path.join(root, "32x32.png"), images.get(32));
fs.writeFileSync(path.join(root, "128x128.png"), images.get(128));
fs.writeFileSync(path.join(root, "128x128@2x.png"), images.get(256));
fs.writeFileSync(path.join(root, "icon.png"), images.get(256));
fs.writeFileSync(path.join(root, "Square30x30Logo.png"), png(30));
fs.writeFileSync(path.join(root, "Square44x44Logo.png"), images.get(44));
fs.writeFileSync(path.join(root, "Square71x71Logo.png"), png(71));
fs.writeFileSync(path.join(root, "Square89x89Logo.png"), png(89));
fs.writeFileSync(path.join(root, "Square107x107Logo.png"), png(107));
fs.writeFileSync(path.join(root, "Square142x142Logo.png"), png(142));
fs.writeFileSync(path.join(root, "Square150x150Logo.png"), images.get(150));
fs.writeFileSync(path.join(root, "Square284x284Logo.png"), png(284));
fs.writeFileSync(path.join(root, "Square310x310Logo.png"), images.get(310));
fs.writeFileSync(path.join(root, "StoreLogo.png"), images.get(64));
fs.writeFileSync(
  path.join(root, "icon.ico"),
  ico([
    { size: 32, png: images.get(32) },
    { size: 48, png: images.get(48) },
    { size: 64, png: images.get(64) },
    { size: 128, png: images.get(128) },
    { size: 256, png: images.get(256) },
  ]),
);
console.log("icons written");
