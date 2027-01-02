// The pictures of slides in the views of a window: whether the photos and plots in them are made for the view.
//
// The web view of Linux drops thin lines from a picture drawn far smaller than it is. The Chromium of these tests does
// not, so they look at how large the pictures are that the page was given.

/**
 * How many pixels wide the picture inside a slide or a page is, and how many the slide is shown with. `image` is the
 * place of the `<img>` of the slide, or of one of its layers.
 */
export const pictureIn = (image) =>
  image.evaluate(async (img) => {
    const svg = await (await fetch(img.src)).text();
    const held = new Image();
    held.src = /<image[^>]*href="(data:image\/[^"]+)"/.exec(svg)?.[1] ?? "";
    await held.decode();
    const slide = img.closest("[data-slide]") ?? img;
    return { pixels: held.naturalWidth, shown: slide.getBoundingClientRect().width * devicePixelRatio };
  });

/**
 * Whether the picture of a slide is made for the size it is shown at: no fewer pixels than the screen gives it, and less
 * than twice as many. That of the sample, whole, is 269 points wide on a slide of 960.
 */
export async function isFitted(image, part = 269 / 960) {
  const { pixels, shown } = await pictureIn(image);
  return pixels >= Math.floor(shown * part) && pixels <= Math.ceil(2 * shown * part);
}
