"use client";
import "@xterm/xterm/css/xterm.css";
import { useCallback, useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent as ReactPointerEvent } from "react";
import { ExternalLink, Maximize2, Minimize2, Terminal, X } from "lucide-react";
import { Button, LinkButton } from "@/components/ui/button";
import { Tag, type Tone } from "@/components/ui/tag";
import { API_ORIGIN, api, message, ok } from "@/lib/api/client";
import { cn } from "@/lib/cn";

export type TerminalState = "connecting" | "connected" | "disconnected" | "error";

export const TERMINAL_STATUS: Record<TerminalState, { label: string; tone: Tone }> = {
  connecting: { label: "Connecting", tone: "info" },
  connected: { label: "Connected", tone: "good" },
  disconnected: { label: "Disconnected", tone: "plain" },
  error: { label: "Error", tone: "bad" },
};

const DEFAULT_HEIGHT = 360;
const MIN_HEIGHT = 180;
const RESIZE_STEP = 32;

function maxDockHeight(): number {
  return Math.max(240, Math.round(window.innerHeight * 0.85));
}

function clampHeight(next: number): number {
  return Math.min(maxDockHeight(), Math.max(MIN_HEIGHT, Math.round(next)));
}

/** Interactive xterm.js pane attached to a running Docker lab container over WebSocket. */
export function TerminalPane({
  labId,
  attempt,
  onStateChange,
  className,
}: {
  labId: string;
  attempt: number;
  onStateChange?: (state: TerminalState, error: string | null) => void;
  className?: string;
}) {
  // Callback ref ensures the effect runs once the DOM node actually mounts (including inside portals or docks).
  const [container, setContainer] = useState<HTMLDivElement | null>(null);
  const onStateChangeRef = useRef(onStateChange);
  const termRef = useRef<import("@xterm/xterm").Terminal | null>(null);

  useEffect(() => {
    onStateChangeRef.current = onStateChange;
  }, [onStateChange]);

  useEffect(() => {
    if (!container) return;
    let cancelled = false;
    let lastState: TerminalState = "connecting";
    let socket: WebSocket | null = null;
    let observer: ResizeObserver | null = null;
    let disposeInput: { dispose: () => void } | null = null;
    let term: import("@xterm/xterm").Terminal | null = null;
    let rafId: number | null = null;

    const report = (next: TerminalState, nextError: string | null) => {
      lastState = next;
      onStateChangeRef.current?.(next, nextError);
    };

    const start = async () => {
      report("connecting", null);
      try {
        const [{ Terminal: Xterm }, { FitAddon }] = await Promise.all([
          import("@xterm/xterm"),
          import("@xterm/addon-fit"),
        ]);
        if (cancelled) return;

        const { ticket } = await ok(
          api.POST("/api/v1/labs/{lab_id}/terminal/ticket", { params: { path: { lab_id: labId } } }),
        );
        if (cancelled) return;

        const fit = new FitAddon();
        term = new Xterm({
          cursorBlink: true,
          fontFamily: "var(--font-overpass-mono), ui-monospace, SFMono-Regular, Menlo, monospace",
          fontSize: 14,
          theme: {
            background: "#141a20",
            foreground: "#eef2f5",
            cursor: "#ffcb3a",
            selectionBackground: "#ffcb3a55",
          },
        });
        termRef.current = term;
        term.loadAddon(fit);
        container.replaceChildren();
        term.open(container);

        const safeFit = () => {
          if (container.clientWidth === 0 || container.clientHeight === 0) return;
          try {
            fit.fit();
          } catch {
            // Container may be mid-transition or hidden; the next ResizeObserver tick will refit.
          }
        };

        const sendResize = () => {
          safeFit();
          if (!socket || socket.readyState !== WebSocket.OPEN || !term) return;
          if (term.cols > 0 && term.rows > 0) {
            socket.send(JSON.stringify({ type: "resize", cols: term.cols, rows: term.rows }));
          }
        };

        const scheduleResize = () => {
          if (rafId !== null) cancelAnimationFrame(rafId);
          rafId = requestAnimationFrame(() => {
            rafId = null;
            if (!cancelled) sendResize();
          });
        };

        safeFit();
        term.focus();

        const wsUrl = `${API_ORIGIN.replace(/^http/, "ws")}/api/v1/labs/${labId}/terminal?ticket=${encodeURIComponent(ticket)}`;
        socket = new WebSocket(wsUrl);
        socket.binaryType = "arraybuffer";

        const encoder = new TextEncoder();
        disposeInput = term.onData((data) => {
          if (socket?.readyState === WebSocket.OPEN) {
            socket.send(encoder.encode(data));
          }
        });

        socket.addEventListener("open", () => {
          if (cancelled) return;
          report("connected", null);
          scheduleResize();
          term?.focus();
        });

        socket.addEventListener("message", (event) => {
          if (cancelled || !term) return;
          if (event.data instanceof ArrayBuffer) {
            term.write(new Uint8Array(event.data));
          } else if (typeof event.data === "string") {
            term.write(event.data);
          }
        });

        socket.addEventListener("error", () => {
          if (cancelled) return;
          report("error", "The terminal connection failed. Try reconnecting.");
        });

        socket.addEventListener("close", (event) => {
          if (cancelled) return;
          if (lastState !== "error") {
            report("disconnected", null);
          }
          if (event.reason && term) {
            term.write(`\r\n[${event.reason}]\r\n`);
          }
        });

        observer = new ResizeObserver(() => scheduleResize());
        observer.observe(container);
      } catch (caught) {
        if (cancelled) return;
        report("error", message(caught));
      }
    };

    void start();

    return () => {
      cancelled = true;
      if (rafId !== null) cancelAnimationFrame(rafId);
      observer?.disconnect();
      disposeInput?.dispose();
      socket?.close();
      termRef.current = null;
      term?.dispose();
    };
  }, [container, labId, attempt]);

  return (
    <div
      ref={setContainer}
      aria-label="Interactive lab terminal"
      onClick={() => termRef.current?.focus()}
      className={cn("overflow-hidden bg-[#141a20]", className)}
    />
  );
}

/** VS Code–style non-modal bottom terminal dock with drag-to-resize and expand controls. */
export function LabTerminalDock({
  labId,
  title,
  onClose,
}: {
  labId: string;
  title: string;
  onClose: () => void;
}) {
  const [state, setState] = useState<TerminalState>("connecting");
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [height, setHeight] = useState(DEFAULT_HEIGHT);
  const [expanded, setExpanded] = useState(false);
  const savedHeightRef = useRef(DEFAULT_HEIGHT);
  const draggingRef = useRef(false);

  const handleStateChange = useCallback((next: TerminalState, nextError: string | null) => {
    setState(next);
    setError(nextError);
  }, []);

  // Keep page content scrollable above the docked panel.
  useEffect(() => {
    const previous = document.body.style.paddingBottom;
    document.body.style.paddingBottom = `${height}px`;
    return () => {
      document.body.style.paddingBottom = previous;
    };
  }, [height]);

  const toggleExpand = () => {
    if (expanded) {
      setHeight(clampHeight(savedHeightRef.current));
      setExpanded(false);
    } else {
      savedHeightRef.current = height;
      setHeight(clampHeight(window.innerHeight * 0.75));
      setExpanded(true);
    }
  };

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    draggingRef.current = true;
    event.currentTarget.setPointerCapture(event.pointerId);
  };

  const onPointerMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (!draggingRef.current) return;
    setExpanded(false);
    setHeight(clampHeight(window.innerHeight - event.clientY));
  };

  const onPointerUp = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (!draggingRef.current) return;
    draggingRef.current = false;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  };

  const onResizeKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key === "ArrowUp") {
      event.preventDefault();
      setExpanded(false);
      setHeight((prev) => clampHeight(prev + RESIZE_STEP));
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      setExpanded(false);
      setHeight((prev) => clampHeight(prev - RESIZE_STEP));
    }
  };

  const badge = TERMINAL_STATUS[state];

  return (
    <section
      aria-label={`Terminal: ${title}`}
      style={{ height }}
      className="fixed inset-x-0 bottom-0 z-40 flex flex-col border-t border-line bg-surface shadow-float lg:left-[15.5rem]"
    >
      <div
        role="separator"
        aria-orientation="horizontal"
        aria-label="Resize terminal"
        aria-valuemin={MIN_HEIGHT}
        aria-valuenow={height}
        tabIndex={0}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
        onKeyDown={onResizeKeyDown}
        className="group flex h-2 shrink-0 cursor-row-resize touch-none items-center justify-center bg-surface hover:bg-sunken focus-visible:bg-sunken focus-visible:outline-none"
      >
        <span className="h-0.5 w-10 rounded-full bg-line-strong/60 transition-colors group-hover:bg-ink/60" />
      </div>
      <header className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-line bg-surface px-3 py-1.5">
        <div className="flex min-w-0 items-center gap-2">
          <Terminal aria-hidden className="size-4 shrink-0 text-muted" />
          <span className="text-sm font-bold text-ink">Terminal</span>
          <span className="hidden truncate text-sm text-muted sm:inline">{title}</span>
          <Tag tone={badge.tone}>{badge.label}</Tag>
        </div>
        <div className="flex items-center gap-1">
          {state === "disconnected" || state === "error" ? (
            <Button size="sm" onClick={() => setAttempt((n) => n + 1)}>Reconnect</Button>
          ) : null}
          <LinkButton
            size="sm"
            variant="quiet"
            href={`/labs/${labId}/terminal`}
            target="_blank"
            rel="noopener noreferrer"
            aria-label="Open terminal in new tab"
          >
            <ExternalLink aria-hidden />
            <span className="hidden sm:inline">New tab</span>
          </LinkButton>
          <Button
            size="sm"
            variant="quiet"
            square
            aria-label={expanded ? "Restore terminal height" : "Maximize terminal"}
            onClick={toggleExpand}
          >
            {expanded ? <Minimize2 aria-hidden /> : <Maximize2 aria-hidden />}
          </Button>
          <Button size="sm" variant="quiet" square aria-label="Close terminal" onClick={onClose}>
            <X aria-hidden />
          </Button>
        </div>
      </header>
      {error ? (
        <p role="alert" className="shrink-0 border-b border-bad bg-bad-soft px-3 py-2 text-sm text-bad">
          {error}
        </p>
      ) : null}
      <TerminalPane
        labId={labId}
        attempt={attempt}
        onStateChange={handleStateChange}
        className="min-h-0 flex-1 bg-[#141a20] p-2"
      />
    </section>
  );
}
