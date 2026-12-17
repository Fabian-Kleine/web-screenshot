"use client"

import { Tabs as TabsPrimitive } from "@base-ui/react/tabs"

import { cn } from "@/lib/cn"

/**
 * Choices on a glass capsule, the chosen one on an accent thumb that slides between
 * them, like a segmented `Picker` on glass. Use the list alone as a segmented control,
 * or add `GlassTabsPanel`s for tabbed content.
 */
function GlassTabs({ className, ...props }: Omit<TabsPrimitive.Root.Props, "className"> & { className?: string }) {
  return <TabsPrimitive.Root data-slot="glass-tabs" className={cn("flex flex-col gap-3", className)} {...props} />
}

function GlassTabsList({
  className,
  children,
  ...props
}: Omit<TabsPrimitive.List.Props, "className"> & { className?: string }) {
  return (
    <TabsPrimitive.List
      data-slot="glass-tabs-list"
      className={cn("glass chrome relative z-0 inline-flex w-fit items-center rounded-full p-0.5", className)}
      {...props}
    >
      {children}
      <TabsPrimitive.Indicator
        data-slot="glass-tabs-thumb"
        className="absolute top-0.5 left-0 -z-10 h-[22px] w-(--active-tab-width) translate-x-(--active-tab-left) rounded-full bg-tint transition-[translate,width] duration-250 ease-snappy"
      />
    </TabsPrimitive.List>
  )
}

function GlassTabsTrigger({
  className,
  ...props
}: Omit<TabsPrimitive.Tab.Props, "className"> & { className?: string }) {
  return (
    <TabsPrimitive.Tab
      data-slot="glass-tabs-trigger"
      className={cn(
        "flex h-[22px] min-w-14 flex-1 items-center justify-center rounded-full px-3 text-callout font-medium whitespace-nowrap text-label outline-none",
        "transition-colors duration-150 data-active:text-tint-foreground data-disabled:opacity-45",
        "focus-visible:focus-ring",
        className,
      )}
      {...props}
    />
  )
}

function GlassTabsPanel({
  className,
  ...props
}: Omit<TabsPrimitive.Panel.Props, "className"> & { className?: string }) {
  return <TabsPrimitive.Panel data-slot="glass-tabs-panel" className={cn("outline-none", className)} {...props} />
}

export { GlassTabs, GlassTabsList, GlassTabsTrigger, GlassTabsPanel }
