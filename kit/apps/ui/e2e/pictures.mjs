// The pictures of slides in the small views: whether the photos and plots in them are made for the view.
//
// The web view of Linux drops thin lines from a picture drawn far smaller than it is. The Chromium of these tests does
// not, so they look at how large the pictures are that the page was given.

/**
 * How many pixels wide the picture inside a slide or a page is, and how many the slide is shown with. `image` is the
 * place of the `<img>` of the slide.
 */
export const pictureIn = (image) =>
  image.evaluate(async (img) => {
    const svg = await (await fetch(img.src)).text();
    const held = new Image();
    held.src = /<image[^>]*href="(data:image\/[^"]+)"/.exec(svg)?.[1] ?? "";
    await held.decode();
    return { pixels: held.naturalWidth, shown: img.getBoundingClientRect().width * devicePixelRatio };
  });

/** Whether a slide is shown with a picture made for its size: the sample's is a third of the slide. */
export async function isSmall(image) {
  const { pixels, shown } = await pictureIn(image);
  return pixels < shown;
}

