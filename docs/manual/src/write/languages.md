# Languages and spelling

## Setting the document language

To change your document's language, choose **View, Document and layout** and set the **Language**. If every word has a red line
under it, that's what to check first. decker uses the language for hyphenation, quotation marks, spell checking and the words
it adds itself, such as "Figure" and "Contents".

A new document is in the same language as decker's menus, unless you choose another one under **New document language** in
**File, Settings…**.

The status bar always shows the language at the cursor.

decker's menus have [a language of their own](../files.md#interface-language), and neither changes the other: with menus in
French, an English document still says "Figure" and "Contents". Only the red boxes that mark a mistake on the page speak the
same language as the menus, because they are for you. In decker Stage, choose **Format, Presentation language…**.

In French, just type ordinary spaces around punctuation. decker prints thin ones before `;`, `!` and `?` and inside
« », and a full one before `:`. A line never breaks at any of them.

References follow French usage too: "la section 2", with a capital only at the start of a sentence. Type `la @eq:flow` or
`de @eq:flow` without thinking about the word decker prints: you get "l'équation (1)" and "de l'équation (1)". Captions start
with "Figure 1 –". If you'd rather have something else, [change it in the layout](layout.md#captions-and-cross-references).

## A passage in another language

Select the passage and click the language in the status bar, or choose **Review, Selection language…**. For a whole
paragraph, choose **Review, Paragraph language…**. In decker Stage, both are in the **Format** menu, and the second is called
**Text box language…**.

![Choosing a language for a passage](../images/write-language.png)

For a whole chapter or section, click its heading and choose the **Section language** in the **Properties** panel. It
covers everything down to the next heading at that level. In an English chapter of a French thesis, you then get
"Table 4.1" instead of "Tableau 4.1", and "Chapter 4" in the header. A list of acronyms you put there is titled
"Acronyms" too, not "Sigles".

Use **No spell check** for text that isn't in any language, such as a data sample or a list of names.

## Spelling

Words that aren't in the dictionary have a red line under them. Right-click one to see suggestions, or press
**Shift+F10** with the cursor in it.

![Suggestions for a word](../images/write-spelling.png)

- **Ignore in document** saves the word with the document, so your co-authors won't see it marked either.
- **Add to dictionary** adds it for you only, in all your documents.

Press **F7** to go to the next marked word and **Shift+F7** for the previous one. To turn the red lines off or on,
click **Spelling: on** in the status bar.

## Dictionaries

decker comes with English (American, British, Canadian and Australian) and French. For other languages, it uses the
dictionaries it finds on your computer, such as LibreOffice's. Run `decker doctor` in a terminal to see which
ones it found.
