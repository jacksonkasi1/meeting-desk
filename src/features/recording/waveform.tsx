import { useEffect, useRef } from "react";
import { useRecording } from "@/stores/recording";

const BAR = 3;
const GAP = 2;
const MIN_HEIGHT = 2;

function draw(canvas: HTMLCanvasElement, values: number[], paused: boolean): void {
  const context = canvas.getContext("2d");
  if (!context) return;
  const { clientWidth: width, clientHeight: height } = canvas;
  const scale = window.devicePixelRatio || 1;
  if (canvas.width !== Math.round(width * scale) || canvas.height !== Math.round(height * scale)) {
    canvas.width = Math.round(width * scale);
    canvas.height = Math.round(height * scale);
  }
  context.setTransform(scale, 0, 0, scale, 0, 0);
  context.clearRect(0, 0, width, height);
  const style = getComputedStyle(canvas);
  // The empty part of the timeline, before any sound was measured.
  context.fillStyle = style.getPropertyValue("--line");
  context.fillRect(0, height / 2 - 0.5, width, 1);
  context.fillStyle = style.getPropertyValue(paused ? "--line-strong" : "--accent");

  const count = Math.min(values.length, Math.floor(width / (BAR + GAP)));
  for (let i = 0; i < count; i += 1) {
    const value = values[values.length - 1 - i] ?? 0;
    const size = Math.max(MIN_HEIGHT, value * height);
    context.beginPath();
    context.roundRect(width - (i + 1) * (BAR + GAP) + GAP, (height - size) / 2, BAR, size, BAR / 2);
    context.fill();
  }
}

/** Each bar is one level measured by the recorder; it only moves with them. */
export function Waveform({ className }: { className?: string }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const redraw = () => {
      const { history, status } = useRecording.getState();
      draw(canvas, history.values, status?.phase !== "recording");
    };
    redraw();
    // The same data, redrawn twice a second instead of ten times.
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    let skipped = 0;
    const unsubscribe = useRecording.subscribe(() => {
      if (still && skipped++ % 5 !== 0) return;
      redraw();
    });
    const resize = new ResizeObserver(redraw);
    resize.observe(canvas);
    const theme = new MutationObserver(redraw);
    theme.observe(document.documentElement, { attributeFilter: ["class"] });
    return () => {
      unsubscribe();
      resize.disconnect();
      theme.disconnect();
    };
  }, []);

  return <canvas ref={ref} role="img" aria-label="Recorded sound level" className={className} />;
}
