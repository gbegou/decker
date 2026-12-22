"""Show the curves of a plot one per click

For a plot drawn with cetz-plot (Insert › Plot in decker Stage), the first curve shows as
the slide comes in, and each click adds the next one: the plot is copied once per curve,
the copies stacked in its place, the copy with k curves appearing at click k − 1 as the
one before it goes. A curve is a line of the plot's markup that holds `plot.add(`.

It works on the plots selected, else on every plot of the presentation with two curves or
more and no builds yet. Run it in Stage: the whole change is one step of Undo.
"""

import decker

pres = decker.current()
if not isinstance(pres, decker.Presentation):
    raise decker.Abort("This macro animates plots of slides: open a presentation in decker Stage.")


def curves(element: decker.Element) -> list[int]:
    """The ranks of the lines of a plot's markup that add a curve."""
    return [rank for rank, line in enumerate(element.text.split("\n")) if "plot.add(" in line]


def with_first(lines: list[str], adds: list[int], count: int) -> str:
    """The markup of the plot with its first ``count`` curves only."""
    left_out = set(adds[count:])
    return "\n".join(line for rank, line in enumerate(lines) if rank not in left_out)


chosen = [one for one in pres.selection.elements if one.kind == "typst"]
if not chosen:
    chosen = [one for slide in pres.slides for one in slide.elements if one.kind == "typst" and not one.steps]
plots = [(one, curves(one)) for one in chosen]
plots = [(one, adds) for one, adds in plots if len(adds) >= 2]
if not plots:
    raise decker.Abort("Select a plot of two curves or more (Insert › Plot makes one).")

slides = {slide.id: slide for slide in pres.slides}
with pres.step("Curves one per click"):
    for plot, adds in plots:
        slide = slides[plot._slide]
        lines = plot.text.split("\n")
        place = plot.rect
        # The plot itself keeps the first curve and goes at click 1.
        plot.text = with_first(lines, adds, 1)
        before = plot
        for count in range(2, len(adds) + 1):
            copy = slide.add_figure(with_first(lines, adds, count), place.x, place.y, place.width, place.height)
            copy.name = f"{plot.name or 'Plot'}, {count} curves"
            copy.appear(count - 1)
            before.disappear(count - 1, seconds=0)
            before = copy
        print(f"Slide {slide.index + 1}: {len(adds)} curves over {len(adds) - 1} click(s).")
