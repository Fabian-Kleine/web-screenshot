import * as React from "react"

import { cn } from "@/lib/cn"

/**
 * An empty state, like SwiftUI's `ContentUnavailableView`: a large grey symbol, a bold
 * title, a short description, and optional actions, centred in the space it has.
 */
function ContentUnavailable({
  icon,
  title,
  description,
  actions,
  className,
  ...props
}: Omit<React.ComponentProps<"div">, "title"> & {
  icon?: React.ReactNode
  title: React.ReactNode
  description?: React.ReactNode
  actions?: React.ReactNode
}) {
  return (
    <div
      data-slot="content-unavailable"
      className={cn(
        "chrome flex h-full min-h-48 w-full flex-col items-center justify-center gap-2 p-6 text-center",
        className,
      )}
      {...props}
    >
      {icon ? <div className="mb-1 flex text-secondary-label [&_svg]:size-11">{icon}</div> : null}
      <h2 className="text-title2 font-bold text-label">{title}</h2>
      {description ? <p className="max-w-80 text-body text-secondary-label">{description}</p> : null}
      {actions ? <div className="mt-2 flex items-center gap-2">{actions}</div> : null}
    </div>
  )
}

export { ContentUnavailable }
