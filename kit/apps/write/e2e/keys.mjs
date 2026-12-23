// Timing keys inside the page: what the speed benchmark and the test of the budgets share.

/** Has the page note when a picture of a page next changes on the screen. Call before it loads. */
export async function spyOnDrawing(page) {
  await page.addInitScript(() => {
    const drawn = { waiting: null };
    globalThis.deckerDrawn = drawn;
    // Resolves with the time of the first frame painted after a page got another picture.
    drawn.next = () => new Promise((resolve) => (drawn.waiting = resolve));
    const isPicture = (node) => node.nodeName === "IMG" || node.querySelector?.("img");
    new MutationObserver((changes) => {
      const pictures = changes.filter(({ type, target, addedNodes }) =>
        target.closest?.(".sheet") && (type === "attributes" ? target.nodeName === "IMG" : [...addedNodes].some(isPicture)));
      if (pictures.length === 0 || !drawn.waiting) return;
      const resolve = drawn.waiting;
      drawn.waiting = null;
      const images = pictures.flatMap(({ target }) => (target.nodeName === "IMG" ? [target] : [...target.querySelectorAll("img")]));
      // The picture is read, then painted: the frame after the next one starts once it was.
      void Promise.all(images.map((image) => image.decode().catch(() => {}))).then(() =>
        requestAnimationFrame(() => setTimeout(() => resolve(performance.now()), 0)));
    }).observe(document, { subtree: true, childList: true, attributes: true, attributeFilter: ["src"] });
  });
}

/** Types letters one after the other, 150 ms apart, and gives how long each took to show. */
export async function typeAndTime(page, letters) {
  const took = [];
  for (const letter of letters) {
    await page.evaluate(() => {
      globalThis.deckerTimed = new Promise((resolve) => {
        addEventListener("keydown", (event) => {
          const pressed = event.timeStamp;
          void globalThis.deckerDrawn.next().then((shown) => resolve(shown - pressed));
        }, { capture: true, once: true });
      });
    });
    await page.keyboard.type(letter);
    const patience = page.waitForTimeout(20000).then(() => null, () => null);
    const time = await Promise.race([page.evaluate(() => globalThis.deckerTimed), patience]);
    if (time === null) throw new Error(`"${letter}" was never shown`);
    took.push(time);
    await page.waitForTimeout(Math.max(0, 150 - time));
  }
  return took;
}
