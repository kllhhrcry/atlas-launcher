interface WheelState {
  current: number;
  target: number;
  lastApplied: number;
  rafId: number | null;
  lastTime: number;
}

function findScrollableContainer(start: HTMLElement | null, deltaY: number): HTMLElement | null {
  let el = start;
  while (el && el !== document.body && el !== document.documentElement) {
    const oy = window.getComputedStyle(el).overflowY;
    if ((oy === "auto" || oy === "scroll" || oy === "overlay") && el.scrollHeight > el.clientHeight + 2) {
      const atTop = el.scrollTop <= 0.5;
      const atBottom = el.scrollTop + el.clientHeight >= el.scrollHeight - 0.5;
      if ((deltaY < 0 && !atTop) || (deltaY > 0 && !atBottom)) return el;
    }
    el = el.parentElement;
  }
  return null;
}

/**
 * Exponentially-damped 120Hz-feel wheel smoother for WebKitGTK / WebView2.
 * Automatically yields if keyboard or programmatic scroll moves scrollTop,
 * and disables cleanly under PerformanceTier === "low".
 */
export function installSmoothWheelScroll(enabled: boolean): () => void {
  if (!enabled || typeof window === "undefined") return () => {};

  const states = new WeakMap<HTMLElement, WheelState>();
  const active = new Set<HTMLElement>();

  const stop = (el: HTMLElement) => {
    const st = states.get(el);
    if (st && st.rafId !== null) {
      cancelAnimationFrame(st.rafId);
      st.rafId = null;
    }
    active.delete(el);
  };

  const step = (el: HTMLElement, now: number) => {
    const st = states.get(el);
    if (!st) {
      active.delete(el);
      return;
    }
    if (Math.abs(el.scrollTop - st.lastApplied) > 6) {
      stop(el);
      return;
    }
    const dt = Math.min((now - st.lastTime) / 1000, 0.05);
    st.lastTime = now;
    const maxScroll = Math.max(0, el.scrollHeight - el.clientHeight);
    st.target = Math.max(0, Math.min(maxScroll, st.target));
    const diff = st.target - st.current;
    if (Math.abs(diff) < 0.35) {
      st.current = st.target;
      el.scrollTop = st.current;
      st.lastApplied = el.scrollTop;
      stop(el);
      return;
    }
    st.current += diff * (1 - Math.exp(-12 * dt));
    el.scrollTop = st.current;
    st.lastApplied = el.scrollTop;
    st.rafId = requestAnimationFrame((t) => step(el, t));
  };

  const onWheel = (e: WheelEvent) => {
    if (e.ctrlKey || Math.abs(e.deltaY) < 0.5) return;
    const targetEl = findScrollableContainer(e.target as HTMLElement | null, e.deltaY);
    if (!targetEl) return;
    e.preventDefault();
    let st = states.get(targetEl);
    if (!st) {
      st = {
        current: targetEl.scrollTop,
        target: targetEl.scrollTop,
        lastApplied: targetEl.scrollTop,
        rafId: null,
        lastTime: performance.now(),
      };
      states.set(targetEl, st);
    }
    if (st.rafId === null) {
      st.current = targetEl.scrollTop;
      st.target = targetEl.scrollTop;
      st.lastApplied = targetEl.scrollTop;
      st.lastTime = performance.now();
    }
    const mult = e.deltaMode === 1 ? 32 : e.deltaMode === 2 ? targetEl.clientHeight : 1;
    st.target += e.deltaY * mult;
    if (st.rafId === null) {
      active.add(targetEl);
      st.rafId = requestAnimationFrame((t) => step(targetEl, t));
    }
  };

  window.addEventListener("wheel", onWheel, { passive: false });
  return () => {
    window.removeEventListener("wheel", onWheel);
    for (const el of Array.from(active)) stop(el);
  };
}
