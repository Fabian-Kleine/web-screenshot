import * as React from "react"

import { capture, DEFAULTS, formatBytes, loadDevices, loadSettings, saveSettings } from "@/api"
import type { Capture, Device, Format, Settings } from "@/api"
import { Button } from "@/components/ui/button"
import { ContentUnavailable } from "@/components/ui/content-unavailable"
import { FormRow, FormSection } from "@/components/ui/form-section"
import { GlassTabs, GlassTabsList, GlassTabsTrigger } from "@/components/ui/glass-tabs"
import {
  PopupButton,
  PopupButtonContent,
  PopupButtonItem,
  PopupButtonSeparator,
  PopupButtonTrigger,
  PopupButtonValue,
} from "@/components/ui/popup-button"
import { Spinner } from "@/components/ui/progress"
import { Slider } from "@/components/ui/slider"
import { TextField } from "@/components/ui/text-field"
import { Toggle } from "@/components/ui/toggle"
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip"
import { cn } from "@/lib/cn"

declare global {
  interface Window {
    /** Set by the native window (wry). Absent in a regular browser. */
    ipc?: { postMessage(message: string): void }
    /** Called by the native window once a save finished. */
    __saved?: (path: string, ok: boolean) => void
  }
}

const IS_APP = !!window.ipc?.postMessage
const SCALES = [1, 2, 3, 4]
const FORMATS: { value: Format; label: string }[] = [
  { value: "png", label: "PNG" },
  { value: "jpeg", label: "JPEG" },
  { value: "webp", label: "WebP" },
]

type Status =
  | { kind: "idle" }
  | { kind: "busy"; url: string; started: number }
  | { kind: "info" | "warn" | "error"; text: string; reveal?: string }

export function App() {
  const [devices, setDevices] = React.useState<Device[]>([])
  const [settings, setSettings] = React.useState<Settings>(DEFAULTS)
  const [ready, setReady] = React.useState(false)
  const [history, setHistory] = React.useState<Capture[]>([])
  const [current, setCurrent] = React.useState<Capture | null>(null)
  const [actualSize, setActualSize] = React.useState(false)
  const [status, setStatus] = React.useState<Status>({ kind: "idle" })
  const urlRef = React.useRef<HTMLInputElement>(null)

  React.useEffect(() => {
    Promise.all([loadDevices(), loadSettings()]).then(([d, s]) => {
      setDevices(d)
      setSettings(s)
      setReady(true)
      urlRef.current?.focus()
    })
  }, [])

  // Persist the form, debounced.
  React.useEffect(() => {
    if (!ready) return
    const t = setTimeout(() => saveSettings(settings), 400)
    return () => clearTimeout(t)
  }, [settings, ready])

  React.useEffect(() => {
    window.__saved = (path, ok) => {
      if (!ok) {
        if (path) setStatus({ kind: "error", text: "Saving failed." })
        return
      }
      setStatus({ kind: "info", text: `Saved to ${path}.`, reveal: path })
    }
    return () => {
      window.__saved = undefined
    }
  }, [])

  const set = <K extends keyof Settings>(key: K, value: Settings[K]) => setSettings((s) => ({ ...s, [key]: value }))

  const chooseDevice = (id: string) => {
    const preset = devices.find((d) => d.id === id)
    setSettings((s) =>
      preset
        ? { ...s, device: id, base: id, width: String(preset.width), height: String(preset.height), scale: preset.scale }
        : { ...s, device: id },
    )
  }

  const setSize = (key: "width" | "height", value: string) => {
    setSettings((s) => {
      const next = { ...s, [key]: value }
      const preset = devices.find((d) => d.id === s.device)
      if (preset && (Number(next.width) !== preset.width || Number(next.height) !== preset.height)) {
        next.device = "custom"
      }
      return next
    })
  }

  const busy = status.kind === "busy"

  const onCapture = async (e?: React.FormEvent) => {
    e?.preventDefault()
    if (busy || !settings.url.trim()) return
    const started = performance.now()
    setStatus({ kind: "busy", url: settings.url, started })
    try {
      const item = await capture(settings, devices, started)
      setHistory((h) => [item, ...h])
      show(item)
    } catch (err) {
      setStatus({ kind: "error", text: err instanceof Error ? err.message : String(err) })
    }
  }

  const show = (item: Capture) => {
    setCurrent(item)
    setActualSize(false)
    setStatus(item.warning ? { kind: "warn", text: item.warning } : { kind: "idle" })
  }

  const onSave = () => {
    if (!current) return
    // In the app window the download handler asks where to save.
    const a = document.createElement("a")
    a.href = current.src
    a.download = current.name
    a.click()
  }

  const canCopy = current?.type === "image/png" && !!navigator.clipboard && "ClipboardItem" in window
  const onCopy = async () => {
    if (!current) return
    try {
      await navigator.clipboard.write([new ClipboardItem({ "image/png": current.blob })])
      setStatus({ kind: "info", text: "Copied to clipboard." })
    } catch (err) {
      setStatus({ kind: "error", text: `Copy failed: ${err instanceof Error ? err.message : err}` })
    }
  }

  // Ctrl+S saves, Ctrl+Shift+C copies.
  React.useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey)) return
      if (e.key.toLowerCase() === "s") {
        e.preventDefault()
        onSave()
      } else if (e.shiftKey && e.key.toLowerCase() === "c" && canCopy) {
        e.preventDefault()
        onCopy()
      }
    }
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  })

  const outW = Math.round(Number(settings.width || 0) * settings.scale)
  const outH = Math.round(Number(settings.height || 0) * settings.scale)
  const maxH = settings.format === "webp" ? 16383 : 65535
  const estimate = settings.fullPage
    ? `Output: ${outW.toLocaleString()} × page height px, up to ${maxH.toLocaleString()} px tall for ${settings.format.toUpperCase()}.`
    : `Output: ${outW.toLocaleString()} × ${outH.toLocaleString()} px.`

  const deviceItems = [
    ...devices.map((d) => ({ value: d.id, label: d.label })),
    { value: "custom", label: "Custom" },
  ]

  return (
    <TooltipProvider>
      <div className="flex h-screen min-h-0 overflow-hidden bg-window text-label">
        <form
          onSubmit={onCapture}
          autoComplete="off"
          className="flex w-[320px] shrink-0 flex-col border-r border-separator bg-fill/40"
        >
          <div className="chrome flex h-12 shrink-0 items-center px-4">
            <h1 className="text-title3 font-semibold">Web Screenshot</h1>
          </div>

          <div className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-3 pb-4">
            <FormSection title="Page">
              <div className="px-2.5 py-2.5">
                <TextField
                  ref={urlRef}
                  size="large"
                  placeholder="example.com or localhost:3000"
                  aria-label="URL"
                  spellCheck={false}
                  value={settings.url}
                  onValueChange={(v) => set("url", v)}
                />
              </div>
            </FormSection>

            <FormSection title="Viewport">
              <FormRow label="Device">
                <PopupButton
                  items={deviceItems}
                  value={settings.device}
                  onValueChange={(v) => v && chooseDevice(v as string)}
                >
                  <PopupButtonTrigger className="min-w-32">
                    <PopupButtonValue />
                  </PopupButtonTrigger>
                  <PopupButtonContent>
                    {devices.map((d) => (
                      <PopupButtonItem key={d.id} value={d.id}>
                        {d.label}
                      </PopupButtonItem>
                    ))}
                    <PopupButtonSeparator />
                    <PopupButtonItem value="custom">Custom</PopupButtonItem>
                  </PopupButtonContent>
                </PopupButton>
              </FormRow>
              <FormRow label="Width" description="CSS pixels">
                <NumberField value={settings.width} min={200} max={3840} onChange={(v) => setSize("width", v)} label="Width" />
              </FormRow>
              <FormRow label="Height" description="CSS pixels">
                <NumberField value={settings.height} min={200} max={3840} onChange={(v) => setSize("height", v)} label="Height" />
              </FormRow>
              <FormRow label="Pixel ratio">
                <GlassTabs value={settings.scale} onValueChange={(v) => set("scale", Number(v))}>
                  <GlassTabsList>
                    {SCALES.map((s) => (
                      <GlassTabsTrigger key={s} value={s} className="min-w-9 px-2">
                        {s}×
                      </GlassTabsTrigger>
                    ))}
                  </GlassTabsList>
                </GlassTabs>
              </FormRow>
            </FormSection>

            <FormSection title="Output" footer={estimate}>
              <FormRow label="Format">
                <GlassTabs value={settings.format} onValueChange={(v) => set("format", v as Format)}>
                  <GlassTabsList>
                    {FORMATS.map((f) => (
                      <GlassTabsTrigger key={f.value} value={f.value} className="min-w-12 px-2">
                        {f.label}
                      </GlassTabsTrigger>
                    ))}
                  </GlassTabsList>
                </GlassTabs>
              </FormRow>
              {settings.format !== "png" ? (
                <FormRow label="Quality">
                  <Slider
                    className="w-28"
                    min={1}
                    max={100}
                    value={settings.quality}
                    onValueChange={(v) => set("quality", Array.isArray(v) ? v[0] : (v as number))}
                    aria-label="Quality"
                  />
                  <span className="w-7 text-right text-callout text-secondary-label tabular-nums">{settings.quality}</span>
                </FormRow>
              ) : null}
              <FormRow label="Full page" description="Stitched past 16,384 px">
                <Toggle checked={settings.fullPage} onCheckedChange={(v) => set("fullPage", v)} aria-label="Full page" />
              </FormRow>
              <FormRow label="Dark mode">
                <Toggle checked={settings.dark} onCheckedChange={(v) => set("dark", v)} aria-label="Dark mode" />
              </FormRow>
            </FormSection>

            <FormSection title="Timing">
              <FormRow label="Extra delay" description="Milliseconds after load">
                <NumberField value={settings.delay} min={0} max={60000} step={250} onChange={(v) => set("delay", v)} label="Extra delay" />
              </FormRow>
              <FormRow label="Load timeout" description="Seconds">
                <NumberField value={settings.timeout} min={5} max={600} onChange={(v) => set("timeout", v)} label="Load timeout" />
              </FormRow>
            </FormSection>
          </div>

          <div className="shrink-0 border-t border-separator p-3">
            <Button
              type="submit"
              variant="prominent"
              size="large"
              className="w-full"
              disabled={busy || !ready || !settings.url.trim()}
            >
              {busy ? "Capturing…" : "Capture"}
            </Button>
          </div>
        </form>

        <main className="flex min-w-0 flex-1 flex-col">
          <div className="chrome flex h-12 shrink-0 items-center gap-2 px-4">
            <div className="mr-auto min-w-0 truncate text-callout text-secondary-label tabular-nums">
              {current
                ? `${current.width.toLocaleString()} × ${current.height.toLocaleString()} px · ${formatBytes(current.size)} · ${(current.ms / 1000).toFixed(1)} s`
                : null}
            </div>
            {current ? (
              <>
                <GlassTabs value={actualSize ? "actual" : "fit"} onValueChange={(v) => setActualSize(v === "actual")}>
                  <GlassTabsList>
                    <GlassTabsTrigger value="fit">Fit</GlassTabsTrigger>
                    <GlassTabsTrigger value="actual">Actual size</GlassTabsTrigger>
                  </GlassTabsList>
                </GlassTabs>
                {canCopy ? (
                  <Tooltip>
                    <TooltipTrigger render={<Button onClick={onCopy} />}>Copy</TooltipTrigger>
                    <TooltipContent>Copy the PNG to the clipboard (Ctrl+Shift+C)</TooltipContent>
                  </Tooltip>
                ) : null}
                <Tooltip>
                  <TooltipTrigger render={<Button variant="prominent" onClick={onSave} />}>
                    {IS_APP ? "Save…" : "Download"}
                  </TooltipTrigger>
                  <TooltipContent>Save the image (Ctrl+S)</TooltipContent>
                </Tooltip>
              </>
            ) : null}
          </div>

          <StatusLine status={status} />

          <div
            className={cn(
              "relative mx-4 min-h-0 flex-1 overflow-auto rounded-card shadow-[inset_0_0_0_0.5px_var(--separator)]",
              "bg-[repeating-conic-gradient(var(--fill)_0_25%,transparent_0_50%)] bg-size-[20px_20px]",
            )}
          >
            {current ? (
              <div className={cn("flex min-h-full justify-center", actualSize ? "w-max min-w-full" : "")}>
                <img
                  src={current.src}
                  alt={`Screenshot of ${current.url}`}
                  className={cn("block h-auto", actualSize ? "max-w-none" : "max-w-full")}
                />
              </div>
            ) : (
              <ContentUnavailable
                icon={<CameraIcon />}
                title="No Capture Yet"
                description="Enter a URL and press Capture. Full page captures taller than 16,384 px are stitched from tiles."
              />
            )}
          </div>

          <div className="flex h-[124px] shrink-0 gap-2.5 overflow-x-auto px-4 py-3" aria-label="Captures this session">
            {history.map((item) => (
              <button
                key={item.id}
                type="button"
                title={item.url}
                onClick={() => show(item)}
                className={cn(
                  "chrome flex w-[120px] flex-none flex-col overflow-hidden rounded-field bg-fill text-left outline-none",
                  "shadow-[inset_0_0_0_0.5px_var(--separator)] focus-visible:focus-ring",
                  item === current && "outline-2 outline-tint",
                )}
              >
                <img src={item.src} alt="" className="h-[72px] w-full object-cover object-top" />
                <span className="truncate px-1.5 py-1 text-footnote text-secondary-label">
                  {item.name.split("-")[0]} {item.width}×{item.height}
                </span>
              </button>
            ))}
          </div>
        </main>
      </div>
    </TooltipProvider>
  )
}

function NumberField({
  value,
  onChange,
  label,
  ...props
}: { value: string; onChange: (v: string) => void; label: string; min: number; max: number; step?: number }) {
  return (
    <TextField
      type="number"
      inputMode="numeric"
      aria-label={label}
      className="w-20 text-right tabular-nums"
      value={value}
      onValueChange={onChange}
      {...props}
    />
  )
}

function StatusLine({ status }: { status: Status }) {
  const [, tick] = React.useReducer((n: number) => n + 1, 0)
  React.useEffect(() => {
    if (status.kind !== "busy") return
    const t = setInterval(tick, 100)
    return () => clearInterval(t)
  }, [status])

  let content: React.ReactNode = null
  if (status.kind === "busy") {
    content = (
      <>
        <Spinner />
        <span className="truncate">
          Capturing {status.url}… {((performance.now() - status.started) / 1000).toFixed(1)} s
        </span>
      </>
    )
  } else if (status.kind !== "idle") {
    content = (
      <>
        <span className="min-w-0 truncate" title={status.text}>
          {status.text}
        </span>
        {status.reveal && IS_APP ? (
          <Button variant="plain" size="small" onClick={() => window.ipc?.postMessage("reveal:" + status.reveal)}>
            Show in Folder
          </Button>
        ) : null}
      </>
    )
  }
  return (
    <div
      role="status"
      aria-live="polite"
      className={cn(
        "flex h-8 shrink-0 items-center gap-2 px-4 text-callout",
        status.kind === "error" ? "text-system-red" : status.kind === "warn" ? "text-system-orange" : "text-secondary-label",
      )}
    >
      {content}
    </div>
  )
}

function CameraIcon() {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.5} strokeLinejoin="round" aria-hidden="true">
      <path d="M3 8.5A2.5 2.5 0 0 1 5.5 6h1.6l1.4-2h7l1.4 2h1.6A2.5 2.5 0 0 1 21 8.5v9a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5z" />
      <circle cx="12" cy="12.5" r="3.75" />
    </svg>
  )
}
