# Captions and references

How a caption looks ("Figure 1. The tank"), and how the text refers to it ("figure 1", "Fig. 1", "(1)"). A person
chooses both, once for the document and again for the kinds that differ.

## Kinds

Everything that has a number has a *kind*, with a key: `figure`, `panel`, `table`, `listing`, `equation`, `section`,
`chapter`, `appendix`, `theorem`, `lemma`… The list is made by the code, in `decker-layout/src/captions.rs`: the macro
`kinds!` declares what decker counts (`Counted`), and each theorem named in the words files (`words/en.toml`) is one
more. A kind that is added there has the options, the panel and the exports without more work. A kind of theorem made
in one document is shown after the others.

`Kind::has()` says which options mean something: a section has no caption of its own, an equation no words beside its
number, a proof nothing to refer to. The panel shows only these.

## In the layout

```toml
[layout.captions]                 # for every kind
label = "short"                   # auto, word, short, number, none
separator = "en-dash"             # auto, period, colon, en-dash, em-dash, space, line-break
style = "bold"                    # auto, plain, bold, italic, small-caps, capitals
size = 0.9                        # as a share of the text
position = "above"                # auto, above, below
align = "left"                    # auto, one-line, centered, left, justified

[layout.captions.kinds.table]     # where tables differ
name = "Board"
plural_name = "Boards"             # without it, "Board 1 and Board 2"
position = "above"

[layout.references]
form = "short"                    # auto, full, short, number, parens, title
page = "yes"                      # auto, yes, no
capitals = "sentence-start"       # auto, always, sentence-start
no_break = true
links = true

[layout.references.kinds.equation]
form = "parens"
```

`auto` is a value like the others, so that a person can go back from what a base layout sets.

What is printed is found in this order: the kind in the document, the document, the base layout (already mixed with the
document when a layout is read), what the kind has by itself (a table has its caption above, a proof its name in
italics), the language of the text. Journals set theirs in their base layout, with the same options.

`ResolvedLayout::caption(key)` and `ResolvedLayout::reference(key)` give the answer, with no `auto` left
(`CaptionLook`, `ReferenceLook`). Every output asks them and decides nothing itself.

Some defaults do not go from the document to a kind:

- a panel keeps its letter and an equation its number, unless they say otherwise themselves;
- an equation and a theorem keep the size of the text.

Four journals write "Fig. 1" and "Theorem 2": their base layouts give the full form to each kind of theorem, as to tables, and
`short` to the rest.

## Words

`decker-layout/words/*.toml` has one file for each language of a document:

| Table | What it says |
|---|---|
| `[captions]` | the usual separator, the spaces around a colon, the caption of the examples |
| `[editions]` | what the editions nobody named are called in the names of files |
| `[sentence]` | small letter inside a sentence, abbreviations after which no sentence starts, elision, articles, words for a range and for a page |
| `[plural]`, `[short]`, `[short_plural]` | the words of each kind |

A section in another language has the words of that language. The language of the interface changes nothing on a page.

## References

In a text, `decker_text::Reference` has the label, other labels, and a form that is `Auto` unless this reference asks
for its own:

| Written | Printed |
|---|---|
| `@fig:tank` | as the layout says |
| `-@fig:tank` | the number |
| `[@fig:tank]{.word}`, `{.short}`, `{.parens}`, `{.title}` | that form |
| `[@fig:tank]{.page}`, `{.with-page}` | the page; the form of the layout, then the page |
| `[@fig:tank; @fig:boat]` | *Figures 1 and 2*; three or more in a row are a range, *Figures 1–3* |

`decker-doc` works out what is printed once for all outputs. `InSentence::of(text, …)` reads a text and gives each of
its references as *pieces* (`reference.rs`): words, and places where the number, the page or the title of a thing goes.
The sentence chooses the capital, the article and the elision (`in_sentence.rs`).

## The panel

The panel Document and layout draws its fields from `apps/ui/src/document/captionFields.ts`, for the document or for the kind
chosen. The kinds and the examples come from `Document::kind_samples` (`decker-doc/src/samples.rs`, `Call::KindSamples`), and the
forms of one reference from `form_samples` (`Call::FormSamples`): what shows is what the page prints, in its language. The
page it says is that of the pages on the screen; page 12 stands in the examples that are about no thing of the document.

## Outputs

| | Captions | References |
|---|---|---|
| Pages and PDF | the template asks for the look of each kind in the language of the place | numbers counted by Typst, with the words of the pieces |
| LaTeX | `caption` options and the words, written out, one form for the whole document; a journal class keeps its own, and the export says what was not applied | the words written out around `\ref`, `\pageref`, `\nameref` |
| Word | fields for the numbers, the words as text, a style for each kind | `REF` and `PAGEREF` fields, the words as text |
| Pandoc | options of `pandoc-crossref` | the forms it has; the words written out for the others |
| PowerPoint | nothing has a number | the words as text |

Typst makes a link of every reference. When links are off, or when the margin of an equation has a word, decker writes
the number that it counted itself.

On a slide, a picture or a table can have a caption, but nothing has a number: what is before the words of a caption
has no meaning there, and the theme says how the words look.
