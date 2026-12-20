/**
 * Keyboard movement in a WAI-ARIA tablist, shared by the docks' tab rows: ArrowRight and
 * ArrowLeft step to the next or previous tab (wrapping round), Home and End go to the first or
 * last.
 */

/** The tab index `key` moves to from tab `index` of `count`, or `null` for any other key. */
export function tabKeyTarget(key: string, index: number, count: number): number | null {
  const last = count - 1;
  switch (key) {
    case 'ArrowRight':
      return (index + 1) % count;
    case 'ArrowLeft':
      return (index + last) % count;
    case 'Home':
      return 0;
    case 'End':
      return last;
    default:
      return null;
  }
}
