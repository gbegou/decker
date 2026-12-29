"""What a script says of a whole document, in the words a person would use, made what the
program keeps: the options of the layout, and the authors with their institutions."""

from __future__ import annotations

from typing import Any, Iterable, Mapping

#: What can be said of an author.
_AUTHOR = {"name": "", "affiliations": [], "email": "", "orcid": "", "corresponding": False}


def newest(bases: Iterable[dict[str, Any]], name: str) -> dict[str, Any]:
    """The template of a name, in its newest version."""
    found = [base for base in bases if base["base"] == name]
    if not found:
        names = ", ".join(dict.fromkeys(base["base"] for base in bases))
        raise ValueError(f"There is no template {name!r}. There are: {names}.")
    return max(found, key=lambda base: int(base["base_version"]))


def with_options(fields: dict[str, Any], options: Mapping[str, Any], inside: str = "") -> dict[str, Any]:
    """The options of a layout, or of one of its groups, with some changed. A name that is not an option
    is refused, with those there are."""
    changed = dict(fields)
    for name, value in options.items():
        if name not in changed:
            where = f"The group {inside!r}" if inside else "The layout"
            raise TypeError(f"{where} has no option {name!r}. It has: {', '.join(changed)}.")
        path = f"{inside}.{name}" if inside else name
        if isinstance(changed[name], dict):
            if not isinstance(value, Mapping):
                raise TypeError(f"{path!r} is a group of options: give a dict, such as {{{next(iter(changed[name]))!r}: …}}.")
            changed[name] = with_options(changed[name], value, path)
        else:
            changed[name] = value
    return changed


def with_authors(meta: dict[str, Any], authors: Iterable[str | Mapping[str, Any]]) -> dict[str, Any]:
    """A title block with these authors: names, or dicts with ``institutions`` by their names. An author who was there
    already keeps what is not said again; an institution nobody has any more is left out."""
    known = {author["name"]: author for author in meta["authors"]}
    institutions = list(meta["affiliations"])
    written = []
    for given in authors:
        said: dict[str, Any] = {"name": given} if isinstance(given, str) else dict(given)
        if "name" not in said:
            raise TypeError("An author has no name: give a dict with 'name', or the name alone.")
        named = said.pop("institutions", None)
        for name in said:
            if name not in _AUTHOR:
                raise TypeError(f"An author has no field {name!r}. There are: name, institutions, email, orcid, corresponding.")
        author = {**_AUTHOR, **known.get(said["name"], {}), **said}
        if named is not None:
            names = [named] if isinstance(named, str) else list(named)
            institutions += [name for name in dict.fromkeys(names) if name not in institutions]
            author["affiliations"] = [institutions.index(name) for name in names]
        written.append(author)
    used = sorted({rank for author in written for rank in author["affiliations"]})
    if used and not 0 <= used[0] <= used[-1] < len(institutions):
        raise ValueError("An author has an institution that is not in the list: name it in 'institutions'.")
    for author in written:
        author["affiliations"] = [used.index(rank) for rank in author["affiliations"]]
    return {**meta, "authors": written, "affiliations": [institutions[rank] for rank in used]}
