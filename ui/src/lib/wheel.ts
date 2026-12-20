/** The mouse wheel scrolls this row sideways. For {@attach}: Svelte listens passively, and a
    passive listener cannot stop the page's own scroll. */
export function wheel(row: HTMLElement) {
  const turn = (event: WheelEvent) => {
    if (row.scrollWidth <= row.clientWidth) return;
    event.preventDefault();
    row.scrollLeft += event.deltaY + event.deltaX;
  };
  row.addEventListener('wheel', turn, { passive: false });
  return () => row.removeEventListener('wheel', turn);
}
