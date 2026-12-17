export type Device = {
  id: string
  label: string
  width: number
  height: number
  scale: number
  mobile: boolean
  touch: boolean
}

export type Format = "png" | "jpeg" | "webp"

/** What the form holds. Stored as-is in the backend's settings.json. */
export type Settings = {
  url: string
  device: string
  /** The preset a custom size started from: its mobile and touch emulation are kept. */
  base: string
  width: string
  height: string
  scale: number
  format: Format
  quality: number
  fullPage: boolean
  dark: boolean
  delay: string
  timeout: string
}

export type Capture = {
  id: number
  url: string
  blob: Blob
  src: string
  type: string
  size: number
  width: number
  height: number
  ms: number
  name: string
  warning: string | null
}

export const DEFAULTS: Settings = {
  url: "",
  device: "desktop",
  base: "desktop",
  width: "1440",
  height: "900",
  scale: 2,
  format: "png",
  quality: 90,
  fullPage: false,
  dark: false,
  delay: "0",
  timeout: "90",
}

export async function loadDevices(): Promise<Device[]> {
  const res = await fetch("/api/devices")
  return res.json()
}

export async function loadSettings(): Promise<Settings> {
  try {
    const s = (await fetch("/api/settings").then((r) => r.json())) as Partial<Settings> & Record<string, unknown>
    if (!s || !s.device) return DEFAULTS
    const merged = { ...DEFAULTS, ...s }
    return {
      ...merged,
      // Older versions stored numbers as strings and the other way around.
      width: String(merged.width),
      height: String(merged.height),
      delay: String(merged.delay ?? "0"),
      timeout: String(merged.timeout ?? "90"),
      scale: Number(merged.scale) || 2,
      quality: Number(merged.quality) || 90,
      base: merged.base || (merged.device !== "custom" ? merged.device : "desktop"),
    }
  } catch {
    return DEFAULTS
  }
}

export function saveSettings(s: Settings) {
  fetch("/api/settings", {
    method: "PUT",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(s),
  }).catch(() => {})
}

let nextId = 1

export async function capture(s: Settings, devices: Device[], started: number): Promise<Capture> {
  const body: Record<string, unknown> = {
    url: s.url,
    device: s.device,
    width: Number(s.width),
    height: Number(s.height),
    scale: s.scale,
    format: s.format,
    quality: s.quality,
    fullPage: s.fullPage,
    colorScheme: s.dark ? "dark" : "light",
    delay: Number(s.delay || 0),
    timeout: Number(s.timeout || 90),
  }
  if (s.device === "custom") {
    const base = devices.find((d) => d.id === s.base)
    if (base) {
      body.mobile = base.mobile
      body.touch = base.touch
    }
  }
  const res = await fetch("/api/screenshot", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  })
  if (!res.ok) {
    const j = await res.json().catch(() => ({}))
    throw new Error(j.error || `Request failed (${res.status})`)
  }
  const blob = await res.blob()
  return {
    id: nextId++,
    url: s.url,
    blob,
    src: URL.createObjectURL(blob),
    type: blob.type,
    size: blob.size,
    width: Number(res.headers.get("x-image-width")),
    height: Number(res.headers.get("x-image-height")),
    ms: Number(res.headers.get("x-capture-ms")) || performance.now() - started,
    name: res.headers.get("x-file-name") || "screenshot",
    warning: res.headers.get("x-warning"),
  }
}

export function formatBytes(n: number) {
  return n > 1048576 ? (n / 1048576).toFixed(1) + " MB" : Math.round(n / 1024) + " KB"
}
