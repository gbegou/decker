"""Show the curves of a plot one per click

For a plot drawn with cetz-plot (Insert › Plot in decker Stage), the first curve shows as
the slide comes in, and each click adds the next one. The plot stays one element: its
markup reads the step it is at in the variable `step` that decker gives it (1, 2, 3…),
and draws a curve once its step has come. Give the plot fixed axes (`x-min`, `y-max`…) if
they must not change as curves come.

It works on the plots selected, else on every plot of the presentation with two curves or
more that comes whole. Run it in Stage: the whole change is one step of Undo.
"""

import decker_kit as decker

pres = decker.current()
if not isinstance(pres, decker.Presentation):
    raise decker.Abort("This macro animates plots of slides: open a presentation in decker Stage.")

CURVE = "plot.add("


def end_of_call(markup: str, start: int) -> int:
    """Where a call that starts at ``start`` ends: after the parenthesis that closes it."""
    depth, quoted = 0, False
    for at in range(start, len(markup)):
        letter = markup[at]
        if letter == '"' and markup[at - 1] != "\\":
            quoted = not quoted
        elif not quoted and letter in "()":
            depth += 1 if letter == "(" else -1
            if depth == 0:
                return at + 1
    return len(markup)


def step_by_step(markup: str) -> str:
    """The markup of a plot with each curve after the first drawn from its own step on."""
    done, rank, at = "", 0, markup.find(CURVE)
    while at >= 0:
        end = end_of_call(markup, at)
        call = markup[at:end]
        rank += 1
        done += markup[:at] + (call if rank == 1 else f"if step >= {rank} {{ {call} }}")
        markup = markup[end:]
        at = markup.find(CURVE)
    return done + markup


chosen = [one for one in pres.selection.elements if one.kind == "typst"]
if not chosen:
    chosen = [one for slide in pres.slides for one in slide.elements if one.kind == "typst"]
plots = [one for one in chosen if one.text.count(CURVE) >= 2 and one.revealed is None]
if not plots:
    raise decker.Abort("Select a plot of two curves or more (Insert › Plot makes one).")

slides = {slide.id: slide for slide in pres.slides}
with pres.step("Curves one per click"):
    for plot in plots:
        curves = plot.text.count(CURVE)
        plot.text = step_by_step(plot.text)
        # The first curve is there as the slide comes in: the first step is at click 0.
        plot.reveal("steps", start=0, steps=curves)
        print(f"Slide {slides[plot._slide].index + 1}: {curves} curves over {curves - 1} click(s).")
