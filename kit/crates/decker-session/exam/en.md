+++
title = ", variant $val.variant$"

[editions.questions]
name = "Questions"
answers = "none"

[editions.answers]
name = "Answers"
answers = "booklet"

[editions.single]
name = "Single booklet"

[editions.key]
name = "Key"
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
