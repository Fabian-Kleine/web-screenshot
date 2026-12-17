import * as React from "react"
import { Progress as ProgressPrimitive } from "@base-ui/react/progress"

import { cn } from "@/lib/cn"

/**
 * `ProgressView`: a bar that fills with the accent, or slides when the value is `null`
 * (indeterminate).
 */
function ProgressBar({
  className,
  ...props
}: Omit<ProgressPrimitive.Root.Props, "className"> & { className?: string }) {
  return (
    <ProgressPrimitive.Root data-slot="progress-bar" className={cn("w-full", className)} {...props}>
      <ProgressPrimitive.Track className="relative h-1.5 w-full overflow-hidden rounded-full bg-fill-secondary">
        <ProgressPrimitive.Indicator className="rounded-full bg-tint transition-[width] duration-300 ease-snappy data-indeterminate:w-2/5 data-indeterminate:animate-[swiftcn-indeterminate_1.2s_ease-in-out_infinite]" />
      </ProgressPrimitive.Track>
    </ProgressPrimitive.Root>
  )
}

/** The spinning wheel of 8 spokes (`ProgressView()` with no value). */
function Spinner({ className, ...props }: React.ComponentProps<"span">) {
  return (
    <span
      role="progressbar"
      aria-label="Loading"
      data-slot="spinner"
      className={cn("relative inline-block size-4 text-secondary-label", className)}
      {...props}
    >
      {Array.from({ length: 8 }, (_, index) => (
        <span
          key={index}
          className="absolute top-0 left-[calc(50%-1px)] h-1/2 w-[2px] origin-bottom"
          style={{ transform: `rotate(${index * 45}deg)` }}
        >
          <span
            className="block h-[55%] w-full rounded-full bg-current"
            style={{ animation: "swiftcn-spinner 0.8s linear infinite", animationDelay: `${(index - 8) * 0.1}s` }}
          />
        </span>
      ))}
    </span>
  )
}

export { ProgressBar, Spinner }
