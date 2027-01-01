# Les mots de decker en français

Pour qui traduit ou relit l'interface en français. La méthode est dans [Translating the interface](translating.md).
Un mot anglais a ici un seul mot français, dans toute l'interface.

## Le ton

- Une commande est à l'infinitif : *Enregistrer*, *Exporter en PDF…*. Son aide aussi : *Insérer une note de bas de page au curseur.*
- Une phrase qui s'adresse à la personne dit *vous* : *Choisissez un autre dossier.*
- Un échec commence par *Impossible de…* : *Impossible d'ouvrir le document.*
- Un état est un participe ou un nom : *Enregistré*, *Composition…*.
- Un titre de menu, un bouton ou un champ n'a de capitale qu'au premier mot.
- *decker* reste en minuscules, même en tête de phrase.
- Les espaces insécables et les apostrophes courbes sont mises par `npm run words:update -- fr`.

## Les mots propres à decker

| Anglais | Français | |
|---|---|---|
| edition | édition | le menu *Edit* s'appelle aussi *Édition*, comme partout |
| tag (a block, a slide) | marqueur | le mot de Zotero ; *étiquette* est pris par *label* |
| Show in | Afficher dans | |
| talk | exposé | l'édition que l'on projette ; aussi la prestation elle-même |
| handout | polycopié | |
| draft | brouillon | |
| build | animation | *effet* est ce que fait une animation |
| click | clic | |
| reveal | affichage progressif | |
| exam | examen | |
| questions (the edition) | énoncé | *sujet* est celui d'un PDF |
| extension | extension | |
| marking grid | grille de notation | |
| answer key | corrigé | |
| answer booklet | cahier de réponses | |
| answer space | zone de réponse | |
| question bank | banque de questions | |
| notation | notation | |
| named value | valeur nommée | |
| variant | variante | |
| library | bibliothèque | le fichier de toutes vos entrées |
| bibliography | bibliographie | les entrées d'un document |
| summary (of a paper) | synthèse | *résumé* traduit *abstract* |
| title block | bloc de titre | |
| layout (of a document) | mise en page | |
| layout (of a slide) | disposition | le mot de PowerPoint |
| theme | thème | |
| placeholder | emplacement réservé | |
| template (document) | modèle | |
| base layout | mise en page de base | |
| chapter in its own file | chapitre dans son propre fichier | |

## Les mots du métier

| Anglais | Français |
|---|---|
| abstract | résumé |
| accept, reject (a change) | accepter, refuser |
| acronym | acronyme |
| alt text | texte alternatif |
| anonymous file | fichier anonyme |
| audience (screen) | (écran du) public |
| bibliography entry | entrée |
| bulleted, numbered list | liste à puces, numérotée |
| caption | légende |
| caption kind | type |
| caption separator | séparateur |
| citation key | clé de citation |
| comment | commentaire |
| crop | rogner |
| cross-reference | renvoi |
| dock, undock (a panel) | ancrer, détacher |
| file name pattern | motif |
| footnote | note de bas de page |
| header, footer | en-tête, pied de page |
| heading | titre |
| hyphenation | césure |
| index entry | entrée d'index |
| keyword | mot-clé |
| label | étiquette |
| listing | bloc de code (dans un renvoi : listing) |
| merge | fusionner |
| outline (of a document) | plan |
| outline (of a shape) | contour |
| panel (of a figure) | sous-figure |
| panel (of the window) | panneau |
| pointer, pen, highlighter | pointeur, stylo, surligneur |
| poster frame | image d'aperçu |
| presenter view | mode présentateur |
| present (a talk) | projeter |
| proof | démonstration |
| properties | propriétés |
| receive, send | recevoir, envoyer |
| record (from doi.org) | notice |
| rehearse | répéter |
| restore (a version) | restaurer |
| settings, options | paramètres, options |
| share | partager |
| shortcut | raccourci |
| slide | diapositive |
| speaker notes | notes de l'orateur |
| style | style |
| table | tableau |
| table of contents | table des matières |
| text box | zone de texte |
| tracked change | modification suivie |
| track changes | suivi des modifications |
| typeset | composer |
| undo, redo | annuler, rétablir |
| unsaved changes | modifications non enregistrées |
| version | version |
| zoom in, out | zoom avant, arrière |

## Ce qui ne se traduit pas

*Typst*, *LaTeX*, *BibTeX*, *Zotero*, *pandoc*, *DOI*, les extensions de fichiers, les noms de champs (`author`, `year`), les
exemples de code, et les marqueurs `talk`, `handout` et `draft` là où ils sont écrits dans un fichier.
