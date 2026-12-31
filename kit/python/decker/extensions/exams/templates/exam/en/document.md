+++
title = "TITLE, variant $val.variant$"

[editions.questions]
name = "Questions"
answers = "none"

[editions.booklet]
name = "Answer booklet"
answers = "booklet"

[editions.spaces]
name = "Paper with answer spaces"

[editions.key]
name = "Answer key"
shows = ["solution"]

[layout.running]
header = { left = "{title}" }
footer = { center = "{page} / {pages}" }
+++

1.  Water leaves an open tank through a small hole, $h = val.depth$ below the surface. How fast does it flow?

    ::: {.answer lines="6" points="2"}
    :::

    ::: {.solution}
    The pressure is the same at the surface and at the hole, so

    $$ v = sqrt(2 g h) = val.speed. $$
    :::
