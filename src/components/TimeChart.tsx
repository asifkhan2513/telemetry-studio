import { useEffect, useRef, useState, type PointerEvent } from "react";
import type { HistoryPoint } from "../types/telemetry";
import { clock } from "../lib/format";

export interface Series {
  name: string;
  color: string;
  value: (p: HistoryPoint) => number;
}

interface Props {
  history: HistoryPoint[];
  series: Series[];
  windowMs: number;
  max: number;
  format: (v: number) => string;
  height?: number;
  label: string;
}

const AXIS = 68;

export function useWidth() {
  const ref = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useEffect(() => {
    if (!ref.current) return;
    const observer = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width));
    observer.observe(ref.current);
    return () => observer.disconnect();
  }, []);
  return [ref, width] as const;
}

export function TimeChart({ history, series, windowMs, max, format, height = 140, label }: Props) {
  const [ref, width] = useWidth();
  const [hover, setHover] = useState<number | null>(null);

  const end = history.at(-1)?.timestampMs ?? 0;
  const points = history.filter((p) => p.timestampMs >= end - windowMs);
  const plot = Math.max(0, width - AXIS);
  const x = (t: number) => plot - ((end - t) / windowMs) * plot;
  const y = (v: number) => 4 + (1 - Math.min(v, max) / max) * (height - 8);

  // A gap (after a pause) starts a new segment rather than drawing across it.
  const segments: HistoryPoint[][] = [];
  for (const p of points) {
    if (p.gap || segments.length === 0) segments.push([]);
    segments[segments.length - 1].push(p);
  }

  const active = hover === null ? undefined : points[Math.min(hover, points.length - 1)];

  function onMove(event: PointerEvent<SVGSVGElement>) {
    const px = event.clientX - event.currentTarget.getBoundingClientRect().left;
    let best = 0;
    points.forEach((p, i) => {
      if (Math.abs(x(p.timestampMs) - px) < Math.abs(x(points[best].timestampMs) - px)) best = i;
    });
    setHover(points.length ? best : null);
  }

  return (
    <div ref={ref} className="relative w-full" style={{ height }}>
      <svg
        width={width}
        height={height}
        role="img"
        aria-label={`${label}. Use left and right arrow keys to read values.`}
        tabIndex={0}
        className="block"
        onPointerMove={onMove}
        onPointerLeave={() => setHover(null)}
        onBlur={() => setHover(null)}
        onKeyDown={(e) => {
          const step = e.key === "ArrowLeft" ? -1 : e.key === "ArrowRight" ? 1 : 0;
          if (!step || !points.length) return;
          e.preventDefault();
          setHover((h) => Math.min(points.length - 1, Math.max(0, (h ?? points.length) + step)));
        }}
      >
        {[1, 0.5, 0].map((f) => (
          <g key={f}>
            <line x1={0} x2={plot} y1={y(max * f)} y2={y(max * f)} stroke="var(--color-line)" />
            <text
              x={width}
              y={y(max * f)}
              dy={f === 1 ? 9 : f === 0 ? 0 : 4}
              textAnchor="end"
              fill="var(--color-muted)"
              fontSize={11}
            >
              {format(max * f)}
            </text>
          </g>
        ))}
        {series.map((s) =>
          segments.map((segment, i) => {
            const line = segment
              .map((p, j) => `${j ? "L" : "M"}${x(p.timestampMs).toFixed(1)},${y(s.value(p)).toFixed(1)}`)
              .join("");
            const first = segment[0];
            const last = segment[segment.length - 1];
            return (
              <g key={`${s.name}-${i}`}>
                {series.length === 1 && (
                  <path
                    d={`${line}L${x(last.timestampMs)},${y(0)}L${x(first.timestampMs)},${y(0)}Z`}
                    fill={s.color}
                    opacity={0.14}
                  />
                )}
                <path d={line} fill="none" stroke={s.color} strokeWidth={2} strokeLinejoin="round" />
              </g>
            );
          }),
        )}
        {active && (
          <g>
            <line
              x1={x(active.timestampMs)}
              x2={x(active.timestampMs)}
              y1={0}
              y2={height}
              stroke="var(--color-muted)"
            />
            {series.map((s) => (
              <circle
                key={s.name}
                cx={x(active.timestampMs)}
                cy={y(s.value(active))}
                r={4}
                fill={s.color}
                stroke="var(--color-surface)"
                strokeWidth={2}
              />
            ))}
          </g>
        )}
      </svg>
      {active && (
        <div
          className="pointer-events-none absolute top-1 z-10 rounded border border-line bg-raised px-2.5 py-1.5 whitespace-nowrap"
          style={x(active.timestampMs) > plot / 2 ? { right: width - x(active.timestampMs) + 8 } : { left: x(active.timestampMs) + 8 }}
        >
          <div className="text-muted">{clock(active.timestampMs)}</div>
          {series.map((s) => (
            <div key={s.name} className="flex justify-between gap-4">
              <span className="flex items-center gap-1.5">
                <span className="h-0.5 w-3" style={{ background: s.color }} />
                {s.name}
              </span>
              <span>{format(s.value(active))}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
