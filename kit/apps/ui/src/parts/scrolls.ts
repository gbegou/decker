// A list that does not show whole says so: an arrow at the end that hides something.
//
// The arrows are drawn by `controls.css` from two marks this puts on the list. Where scroll bars
// hide until they are used, as on a Mac, nothing else would tell that a menu goes on.

/** Marks a list that scrolls with `data-above` and `data-below` while something of it is hidden there. */
export function scrolls(list: HTMLElement): { destroy: () => void } {
  const look = () => {
    // A pixel of tolerance: at some zooms the last place is not a whole number.
    list.toggleAttribute("data-above", list.scrollTop > 1);
    list.toggleAttribute("data-below", list.scrollTop + list.clientHeight < list.scrollHeight - 1);
  };
  look();
  list.addEventListener("scroll", look, { passive: true });
  const watch = new ResizeObserver(look);
  watch.observe(list);
  return {
    destroy: () => {
      list.removeEventListener("scroll", look);
      watch.disconnect();
    },
  };
}
