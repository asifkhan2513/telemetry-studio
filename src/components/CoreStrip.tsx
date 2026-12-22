import { useEffect, useRef, useState, type PointerEvent } from "react";
import type { HistoryPoint } from "../types/telemetry";
import { clock, percent } from "../lib/format";
import { useWidth } from "./TimeChart";

// One hue, dark to light, so lightness alone carries the value.
const STOPS = [
  [24, 33, 45],
  [22, 62, 112],
  [42, 110, 196],
  [96, 165, 250],
  [214, 234, 255],
];

function heat(value: number): string {
  const t = (Math.min(100, Math.max(0, value)) / 100) * (STOPS.length - 1);
  const i = Math.min(STOPS.length - 2, Math.floor(t));
  const [r, g, b] = STOPS[i].map((c, k) => Math.round(c + (STOPS[i + 1][k] - c) * (t - i)));
  return `rgb(${r},${g},${b})`;
}

const LABEL = 44;

/** Every logical core over time: one row per core, one column per sample. */
export function CoreStrip({ history, capacity }: { history: HistoryPoint[]; capacity: number }) {
  const [ref, width] = useWidth();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [hover, setHover] = useState<{ column: number; core: number } | null>(null);

  const cores = history.at(-1)?.cores.length ?? 0;
  const row = cores ? Math.max(3, Math.min(22, Math.floor(280 / cores))) : 0;
  const height = cores * row;
  const plot = Math.max(0, width - LABEL);
  const column = plot / capacity;
  const offset = capacity - history.length;

  useEffect(() => {
    const element = canvas.current;
    const context = element?.getContext("2d");
    if (!element || !context) return;
    const scale = window.devicePixelRatio || 1;
    element.width = plot * scale;
    element.height = height * scale;
    context.scale(scale, scale);
    history.forEach((p, i) => {
      p.cores.forEach((value, core) => {
        context.fillStyle = heat(value);
        context.fillRect((offset + i) * column, core * row, Math.ceil(column), row - 1);
      });
    });
  }, [history, plot, height, row, column, offset]);

  function onMove(e: PointerEvent<HTMLCanvasElement>) {
    const box = e.currentTarget.getBoundingClientRect();
    setHover({
      column: Math.floor((e.clientX - box.left) / column),
      core: Math.floor((e.clientY - box.top) / row),
    });
  }

  const point = hover ? history[hover.column - offset] : undefined;
  const value = point && hover ? point.cores[hover.core] : undefined;
  const every = Math.max(1, Math.ceil(14 / Math.max(row, 1)));

  return (
    <div ref={ref}>
      <div className="relative" style={{ height }}>
        {Array.from({ length: cores }, (_, i) =>
          i % every === 0 ? (
            <span key={i} className="text-muted absolute left-0 text-[11px]" style={{ top: i * row, lineHeight: `${Math.max(row, 12)}px` }}>
              {i}
            </span>
          ) : null,
        )}
        <canvas
          ref={canvas}
          role="img"
          aria-label="Utilization of each logical core over time"
          className="absolute top-0 rounded-sm bg-canvas"
          style={{ left: LABEL, width: plot, height }}
          onPointerMove={onMove}
          onPointerLeave={() => setHover(null)}
        />
      </div>
      <div className="text-muted mt-1 flex justify-between text-[11px]" style={{ paddingLeft: LABEL }}>
        <span>{capacity} samples ago</span>
        <span>Now</span>
      </div>
      <div className="text-muted mt-2 flex flex-wrap items-center justify-between gap-2" style={{ paddingLeft: LABEL }}>
        <span className="flex items-center gap-2">
          0%
          <span className="h-2 w-28 rounded-sm" style={{ background: `linear-gradient(90deg, ${[0, 25, 50, 75, 100].map(heat).join(",")})` }} />
          100%
        </span>
        <span className="text-ink">
          {point && hover && value !== undefined
            ? `Core ${hover.core} at ${clock(point.timestampMs)}: ${percent(value)}`
            : ""}
        </span>
      </div>
    </div>
  );
}
