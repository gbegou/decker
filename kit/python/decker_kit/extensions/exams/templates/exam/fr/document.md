+++
title = "TITLE, sujet $val.variant$"

[editions.questions]
name = "Questions"
answers = "none"

[editions.booklet]
name = "Cahier de réponses"
answers = "booklet"

[editions.spaces]
name = "Sujet avec espaces de réponse"

[editions.key]
name = "Corrigé"
shows = ["solution"]

[layout.running]
header = { left = "{title}" }
footer = { center = "{page} / {pages}" }
+++

1.  L'eau d'un réservoir ouvert s'écoule par un petit trou, à $h = val.depth$ sous la surface. Quelle est sa vitesse ?

    ::: {.answer lines="6" points="2"}
    :::

    ::: {.solution}
    La pression est la même à la surface et à la sortie du trou, donc

    $$ v = sqrt(2 g h) = val.speed. $$
    :::
