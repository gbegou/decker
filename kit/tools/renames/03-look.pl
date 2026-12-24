# The rules of 03-look.sh, applied to each file given (see there).
use strict;
use warnings;
undef $/;

# Files about how an element stands at an instant of a talk: there "look" is its appearance.
my $instant = qr{slides/(timeline(\.test)?|clickView|present)\.ts$|LayeredSlide\.svelte$|SlideVideos\.svelte$
  |decker-slides/src/(animation|element)\.rs$|pptx/builds\.rs$|typeset/src/slides/(elements|frames|kinds|layers)\.rs$
  |_builds\.py$}x;
# Files about slides brought from another presentation: there it is their formatting, as the window says.
my $brought = qr{(reuse|assistant|bring|call)\.rs$|reuse(\.svelte|\.test)?\.(ts|mjs|py)$|SlidePicker\.svelte$|Reuse\.svelte$
  |decker/presentation\.py$|tests/slides_reuse\.rs$|python/README\.md$}x;
# Files whose own names say `look` for a style.
my $style = qr{slides/starter\.rs$|decker-slides/src/(theme|format/write)\.rs$|talk/ink\.ts$}x;

for my $file (@ARGV) {
  open(my $in, '<', $file) or die "$file: $!";
  my $text = <$in>;
  close $in;
  my $before = $text;

  # Sentences where another word says it better.
  $text =~ s/the look of a presentation, without its slides/the layouts and the themes of a presentation, without its slides/g;
  $text =~ s/making a presentation that has its look/making a presentation that has its layouts/g;
  $text =~ s/it has their look instead/it has theirs instead/g;
  $text =~ s/The look of the talk starts another one/The layouts of the talk start another one/g;
  $text =~ s/The look alone, by way of/The layouts alone, by way of/g;
  $text =~ s/is a theme of Office's look: it comes/is Office's theme: it comes/g;
  $text =~ s/The look a new presentation starts with: a theme and the seven usual layouts/What a new presentation starts with: a theme and the seven usual layouts/g;
  $text =~ s/A presentation with the starting look/A presentation with the starting theme/g;
  $text =~ s/for the co-author to give a look\b/for the co-author to change/g;
  $text =~ s/the look of a style of the same name/what a style of the same name says/g;
  $text =~ s/The look of a\ntalk \(themes, layouts\) and its title block cannot be proposed/The\nthemes, the layouts and the title block of a talk cannot be proposed/g;
  $text =~ s/A look is what `/An appearance is what `/g;
  $text =~ s/(puts a picture at) a look, moved/$1 an appearance, moved/g;
  $text =~ s/content given a look; what the look does not have/content given a style; what the style does not have/g;
  $text =~ s/at the look of the click/at the appearance of the click/g;
  $text =~ s/the element's look \(place/the element's appearance (place/g;
  $text =~ s/played from the look at/played from the appearance at/g;
  $text =~ s/whose pictures are put at its look/whose pictures are put at its appearance/g;

  # Names used in several files.
  $text =~ s/\bshown\.look\b/shown.appearance/g;
  $text =~ s/\bBroughtLook\b/BroughtFormatting/g;
  $text =~ s/\bTextLook\b/TextStyle/g;
  $text =~ s/\btext_look\b/text_style/g;
  $text =~ s/\blookAt\b/appearanceAt/g;
  $text =~ s/\blook_at\b(?=\()/appearance_at/g;
  $text =~ s/\blook_before\b/appearance_before/g;
  $text =~ s/\bkeep_look\b/keep_formatting/g;
  $text =~ s/\blook_of\b(?=`|"|: Option<String>|\.map)/layouts_from/g;
  $text =~ s/picker\.look\b/picker.formatting/g;
  $text =~ s/(animation::\{[^}]*)\bLook\b/$1Appearance/g;
  $text =~ s/With \*our\*\n   look,/With *our*\n   formatting,/g;
  $text =~ s/decker_slides::Look\b/decker_slides::Appearance/g;
  $text =~ s/`Look::at/`Appearance::at/g;
  if ($text =~ /decker_slides::(\{[^}]*\bLook\b)/) { $text =~ s/\bLook\b(?! at)/Appearance/g }

  # Names of one file.
  if ($file =~ m{decker-convert/src/pptx/(text|elements|tables)\.rs$}) {
    $text =~ s/\bLook\b(?! at)/RunDefaults/g;
    $text =~ s/\blook\b(?=:|,|\.|\)| = )/defaults/g;
  } elsif ($file =~ m{from_pptx/text\.rs$}) {
    $text =~ s/\bLook\b/CommonStyle/g;
    $text =~ s/\blook\b(?=:|,|\.|\)| = |;)/common/g;
  } elsif ($file =~ m{edit/painter\.rs$}) {
    $text =~ s/\bLookOf\b/CopiedStyle/g;
    $text =~ s/\blook_of\b/copied_style/g;
    $text =~ s/\blook\b(?=:|\.\w|\)| = )/copied/g;
  } elsif ($file =~ m{decker-convert/src/docx/(floats|listings)\.rs$}) {
    $text =~ s/\blook\b(?= = |,)/properties/g;
  } elsif ($file =~ m{decker-mcp/src/tools/keep\.rs$}) {
    $text =~ s/\blook\b(?=\.| = |\||\)| \{|\.is)(?!::)/from/g;
  } elsif ($file =~ m{decker-slides/tests/appearance\.rs$}) {
    $text =~ s/\blooks\b(?=:|\.|\[)/styles/g;
    $text =~ s/\{looks:/{styles:/g;
    $text =~ s/\|look\| look\./|style| style./g;
  }

  if ($file =~ $instant) {
    $text =~ s/\blook_of\b/appearance_of/g;
    $text =~ s/\blookOf\b/appearanceOf/g;
    $text =~ s/\bLook\b(?! at)/Appearance/g;
  } elsif ($file =~ $style) {
    $text =~ s/\blook\b(?= = |\()/style/g;
    $text =~ s/\blook\b(?=\.\w|, &|, heading)/style/g;
    $text =~ s/\.\.\.look\b/...style/g;
  }
  $text =~ s/appearance_of\b/appearance_of/g;
  $text =~ s/\blook_of\b(?=\(element|;)/appearance_of/g;

  # The noun: the word it becomes depends on the file, and on what it is the look of.
  my $word = $file =~ $instant ? 'appearance' : $file =~ $brought ? 'formatting' : 'style';
  if ($file =~ $instant || $file =~ $brought) {
    # What is left as a name.
    $text =~ s/look=_LOOKS\[look\]/formatting=_FORMATTING[formatting]/g;
    $text =~ s/\blook\b(?=:|,|\.\w|\)|\]|;| = | \}| \?|=\{)/$word/g;
    $text =~ s/^(\s+)look$/$1$word/gm;
    $text =~ s/(\{|\(|bind:group=\{|\.\.\.|say\()look\b/$1$word/g;
    $text =~ s/name="look"/name="$word"/g;
    $text =~ s/"look"(?=: )/"$word"/g;
    $text =~ s/`look`/`$word`/g;
    $text =~ s/\blook="(ours|theirs|mine)"/$word="$1"/g;
    $text =~ s/if look not in/if formatting not in/g;
    $text =~ s/"look must be/"formatting must be/g;
    $text =~ s/\b_LOOKS\b/_FORMATTING/g;
    $text =~ s/match look \{/match $word {/g;
    $text =~ s/\blook == /$word == /g;
    $text =~ s/\(look === /($word === /g;
  }
  if ($file !~ m{design-system\.md$|saving\.rs$|tools/see\.rs$|manual/README\.md$|dev/README\.md$|roadmap\.md$|recipes\.md$}) {
    my $verb = qr{(?! at\b| after\b| like\b| for\b| up\b| as\b| can\b| otherwise\b| different)};
    # Text, its placeholder and its characters have a style wherever they are spoken of.
    $text =~ s/\b([Tt]he|its|their|with the) look(s?) of (each kind of|the first|the text|its text|their text|its placeholder|their placeholder|a placeholder|a body|characters|the characters|all the characters|the words)/$1 style$2 of $3/g;
    my $few = $word eq 'formatting' ? '' : 's';
    my $nouns = qr{the|The|its|Its|their|Their|own|same|this|starting|whose|code|each|Every|placeholder|theme's|another|emoji|presentation's|Office's|run's|element's};
    $text =~ s/(\b(?:$nouns)(?:\s+(?:\/\/[\/!]?|\*|#)?\s*| ))look\b$verb(?!\()/$1$word/g;
    $text =~ s/(\b(?:$nouns) )looks\b(?! )/$1$word$few/g;
    $text =~ s/\b(their|the) looks /$1 $word$few /g;
    $text =~ s/\bthe looks\b/the $word$few/g;
    my $article = $word eq 'appearance' ? 'an' : 'a';
    $text =~ s/(?<!costs )(?<!worth )(?<!needs )(?<!and )(?<!machine )\ba look\b$verb/$article $word/g;
    $text =~ s/\ba new look\b/a new style/g;
    $text =~ s/\bchange(s?) of look\b/change$1 of style/g;
    $text =~ s/\bnot looks\b/not styles/g;
    $text =~ s/are looks decker's/are styles decker's/g;
    $text =~ s/paragraphs and looks/paragraphs and styles/g;
    $text =~ s/spaces, looks, links/spaces, styles, links/g;
    $text =~ s/Slides and looks go/Slides and their formatting go/g;
    $text =~ s/headings_paragraphs_and_looks/headings_paragraphs_and_styles/g;
    $text =~ s/new_words_take_the_look_of/new_words_take_the_style_of/g;
    $text =~ s/a_change_of_look_alone/a_change_of_style_alone/g;
    $text =~ s/a_text_box_takes_the_look_of/a_text_box_takes_the_style_of/g;
    $text =~ s/take_their_place_and_look_from/take_their_place_and_style_from/g;
    $text =~ s/their place and look from/their place and style from/g;
    $text =~ s/slides_that_keep_their_look_bring/slides_that_keep_their_formatting_bring/g;
    $text =~ s/a_look_takes_the_changes/an_appearance_takes_the_changes/g;
  }

  next if $text eq $before;
  open(my $out, '>', $file) or die "$file: $!";
  print $out $text;
  close $out;
}
