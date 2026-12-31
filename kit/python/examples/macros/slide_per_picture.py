"""Make a slide for every figure

Adds a slide, with the figure's name as its title and the picture on it, for each picture in
the figures folder of the presentation (or, when it has none, of the folder above it: a talk
that sits beside its paper). A picture that is on a slide already is left out, so that the
macro can be run again when new figures were drawn. The slides are added at the end.

Run it in Stage: the new slides are one step of Undo.
"""

from pathlib import Path

import decker_kit as decker

pres = decker.current()
if not isinstance(pres, decker.Presentation):
    raise decker.Abort("This macro makes slides: open a presentation in decker Stage.")

folder = next((place for place in (pres.path / "figures", pres.path.parent / "figures") if place.is_dir()), None)
if folder is None:
    raise decker.Abort("There is no figures folder beside the presentation, or one level above it.")

shown = {Path(element.source).name for slide in pres.slides for element in slide.elements if element.kind == "picture"}
layout = next((name for name in pres.layouts if "title" in name.lower() and "only" in name.lower()), None)
layout = layout or ("Title and content" if "Title and content" in pres.layouts else None)

added = 0
for picture in sorted(folder.iterdir()):
    if picture.suffix.lower() not in (".svg", ".png", ".jpg", ".jpeg", ".pdf") or picture.name in shown:
        continue
    slide = pres.add_slide(layout=layout)
    slide.placeholder("title").text = picture.stem.replace("_", " ").replace("-", " ").capitalize()
    slide.add_picture(picture)
    print(f"{picture.name}: slide {slide.index + 1}")
    added += 1

print(f"{added} slide(s) added." if added else "Every picture of the figures folder is on a slide already.")
