import * as React from "react";
import { Command as CommandPrimitive } from "cmdk";

export function Command({ className = "", ...props }: React.ComponentProps<typeof CommandPrimitive>) {
  return <CommandPrimitive data-slot="command" className={`ad-command ${className}`} {...props} />;
}

export function CommandInput({ className = "", ...props }: React.ComponentProps<typeof CommandPrimitive.Input>) {
  return (
    <div className="ad-command-input-wrap" data-slot="command-input-wrap">
      <CommandPrimitive.Input data-slot="command-input" className={`ad-command-input ${className}`} {...props} />
    </div>
  );
}

export function CommandList({ className = "", ...props }: React.ComponentProps<typeof CommandPrimitive.List>) {
  return <CommandPrimitive.List data-slot="command-list" className={`ad-command-list ${className}`} {...props} />;
}

export function CommandItem({ className = "", ...props }: React.ComponentProps<typeof CommandPrimitive.Item>) {
  return <CommandPrimitive.Item data-slot="command-item" className={`ad-command-item ${className}`} {...props} />;
}

export function CommandEmpty({ className = "", ...props }: React.ComponentProps<typeof CommandPrimitive.Empty>) {
  return <CommandPrimitive.Empty data-slot="command-empty" className={`ad-command-empty ${className}`} {...props} />;
}
