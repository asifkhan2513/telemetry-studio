import type { ReactNode } from "react";

/** Regions are separated by 1px rules: the grid gap shows the line colour. */
export function Sheet({ children }: { children: ReactNode }) {
  return <div className="grid grid-cols-12 gap-px bg-line border-b border-line">{children}</div>;
}

export function Panel({
  title,
  aside,
  className = "col-span-12",
  children,
}: {
  title: string;
  aside?: ReactNode;
  className?: string;
  children: ReactNode;
}) {
  return (
    <section className={`bg-surface min-w-0 px-5 py-4 ${className}`}>
      <header className="mb-3 flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <h2 className="text-sm font-semibold">{title}</h2>
        {aside && <div className="text-muted">{aside}</div>}
      </header>
      {children}
    </section>
  );
}

export function Readout({
  value,
  label,
  size = "text-4xl",
}: {
  value: string;
  label: string;
  size?: string;
}) {
  return (
    <div className="min-w-0">
      <div className={`readout ${size}`}>{value}</div>
      <div className="text-muted mt-1.5">{label}</div>
    </div>
  );
}

export function Meter({ value, tone = "bg-read", label }: { value: number; tone?: string; label: string }) {
  const width = Math.min(100, Math.max(0, value));
  return (
    <div
      role="meter"
      aria-label={label}
      aria-valuenow={Math.round(width)}
      aria-valuemin={0}
      aria-valuemax={100}
      className="h-1.5 w-full overflow-hidden rounded-full bg-raised"
    >
      <div className={`h-full rounded-full ${tone}`} style={{ width: `${width}%` }} />
    </div>
  );
}

export function Legend({ items }: { items: [string, string][] }) {
  return (
    <span className="flex gap-4">
      {items.map(([name, color]) => (
        <span key={name} className="flex items-center gap-1.5">
          <span className="h-0.5 w-3" style={{ background: color }} />
          {name}
        </span>
      ))}
    </span>
  );
}
