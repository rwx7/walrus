// dump-to-hex.mjs
import colors from "tailwindcss/colors";
import Color from "colorjs.io";

function walk(v) {
  if (typeof v === "string") {
    if (!v.startsWith("oklch")) return v;
    const c = new Color(v);
    // Convert to sRGB and format as hex (includes alpha if present)
    return c.to("srgb").toString({ format: "hex" });
  }
  if (Array.isArray(v)) return v.map(walk);
  if (v && typeof v === "object") {
    return Object.fromEntries(
      Object.entries(v).map(([k, val]) => [k, walk(val)]),
    );
  }
  return v;
}

console.log(JSON.stringify(walk(colors), null, 2));
