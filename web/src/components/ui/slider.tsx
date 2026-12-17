"use client"

import { Slider as SliderPrimitive } from "@base-ui/react/slider"

import { cn } from "@/lib/cn"

/** A macOS slider: a thin track filled with the accent up to a white knob. */
function Slider({
  className,
  ...props
}: Omit<SliderPrimitive.Root.Props, "className"> & { className?: string }) {
  return (
    <SliderPrimitive.Root data-slot="slider" className={cn("w-full", className)} {...props}>
      <SliderPrimitive.Control className="chrome flex h-5 w-full touch-none items-center data-disabled:opacity-45">
        <SliderPrimitive.Track className="relative h-1 w-full rounded-full bg-fill-secondary">
          <SliderPrimitive.Indicator className="rounded-full bg-tint" />
          <SliderPrimitive.Thumb
            data-slot="slider-thumb"
            className={cn(
              "h-4 w-6 rounded-full bg-white outline-none",
              "shadow-[0_0_0_0.5px_rgb(0_0_0/0.12),0_1px_3px_rgb(0_0_0/0.25)]",
              "transition-[scale] duration-150 ease-snappy data-dragging:scale-110",
              "has-[:focus-visible]:focus-ring",
            )}
          />
        </SliderPrimitive.Track>
      </SliderPrimitive.Control>
    </SliderPrimitive.Root>
  )
}

export { Slider }
