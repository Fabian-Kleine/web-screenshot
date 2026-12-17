import { Switch as SwitchPrimitive } from "@base-ui/react/switch"
import { cva, type VariantProps } from "class-variance-authority"

import { cn } from "@/lib/cn"

/**
 * A macOS switch (`Toggle` with `.toggleStyle(.switch)`): a capsule that fills with the
 * accent, and a white knob that slides across. Sizes match `controlSize`.
 */
const toggleVariants = cva(
  [
    "chrome group/toggle relative inline-flex shrink-0 items-center rounded-full p-0.5 outline-none",
    "bg-fill-secondary shadow-[inset_0_0_0_0.5px_rgb(0_0_0/0.06)] transition-colors duration-200 ease-snappy",
    "data-checked:bg-tint focus-visible:focus-ring data-disabled:opacity-45",
  ],
  {
    variants: {
      size: {
        mini: "h-4 w-[26px]",
        small: "h-[18px] w-8",
        regular: "h-[22px] w-[38px]",
      },
    },
    defaultVariants: { size: "regular" },
  },
)

type ToggleProps = Omit<SwitchPrimitive.Root.Props, "className"> &
  VariantProps<typeof toggleVariants> & { className?: string }

function Toggle({ className, size, ...props }: ToggleProps) {
  return (
    <SwitchPrimitive.Root data-slot="toggle" className={cn(toggleVariants({ size }), className)} {...props}>
      <SwitchPrimitive.Thumb
        data-slot="toggle-thumb"
        className={cn(
          "block aspect-square h-full rounded-full bg-white shadow-[0_0_0_0.5px_rgb(0_0_0/0.08),0_1px_2.5px_rgb(0_0_0/0.25)]",
          "transition-transform duration-200 ease-snappy",
          size === "mini"
            ? "data-checked:translate-x-2.5"
            : size === "small"
              ? "data-checked:translate-x-3.5"
              : "data-checked:translate-x-4",
        )}
      />
    </SwitchPrimitive.Root>
  )
}

export { Toggle, toggleVariants, type ToggleProps }
