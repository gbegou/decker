# The replacements of `01-work-entry.sh`, line by line.
use strict;
use warnings;

# Names with one meaning everywhere.
my %names = (
    LibraryWork => 'LibraryEntry', WorkEdit => 'BibEntryEdit', WorkField => 'BibEntryField',
    WorkChanged => 'BibEntriesChanged', WorksChanged => 'BibEntriesChanged',
    ChangeWorks => 'ChangeBibEntries', changeWorks => 'changeBibEntries',
    change_works => 'change_bib_entries', change_works_of_slides => 'change_bib_entries_of_slides',
    AddWorks => 'AddEntries', add_works => 'add_entries', addWorks => 'addBibEntries',
    RemoveWork => 'RemoveEntry', remove_work => 'remove_entry',
    import_works => 'import_bib_entries', importWorks => 'importBibEntries',
    rename_works => 'rename_entries', rename_works_in => 'rename_entries_in',
    emptyWork => 'emptyBibEntry', newWork => 'newBibEntry', filterWorks => 'filterBibEntries',
    sortWorks => 'sortBibEntries', worksField => 'bibFileField', worksChosen => 'bibFileChosen',
    looksLikeWorks => 'looksLikeBibliography', works_view => 'bib_entries_view',
    works_of => 'bib_entries_of', works_with => 'bib_entries_with',
    listed_works => 'listed_entries', exported_works => 'exported_entries',
    carry_works => 'carry_entries', same_work => 'same_bib_entry', work_text => 'entry_text',
    WorkForm => 'BibEntryForm', WorkRow => 'BibEntryItem', WORKS => 'ENTRIES', NEW_WORKS => 'NEW_BIBLIOGRAPHY',
);
my $names = join '|', sort { length $b <=> length $a } keys %names;

# Words with hyphens or quotes around them: codes, classes, keys of texts.
my @parts = (
    [ qr/\bunknown-work\b/,               'unknown-entry' ],
    [ qr/\bwork-form\b/,                  'bib-entry-form' ],
    [ qr/\bbibliography-work\b/,          'bibliography-entry' ],
    [ qr/\b(decker-)?listed-works\b/,     sub { ( $1 // '' ) . 'listed-entries' } ],
    [ qr/\bdata-works-file\b/,            'data-bib-file' ],
    [ qr/"works\.imported"/,              '"entries.imported"' ],
    [ qr/"(bibliography\.mode|keywords)\.works"/, sub { "\"$1.entries\"" } ],
    [ qr/\bworks\.rs\b/,                  sub { 'bib_entries.rs' } ],
    [ qr/\bworks\.ts\b/,                  'bibEntries.ts' ],
    [ qr{(parts/bibliography|\.\./bibliography|"\.)/works"}, sub { "$1/bibEntries\"" } ],
);

# Files where "a work" is always an item of a bibliography.
my $about = qr{
      parts/bibliography/ | library/src/(?:BibliographyWindow|EntryDetail|EntryList|Filters|SeveralEntries|ExportBox|offers)
    | ui/src/library/browse | write/e2e/(?:bibliography|managers|insert) | stage/e2e/text | ui/src/slides/text\.ts
    | session/src/(?:bib_entries|library|check|complete)\.rs | session/src/open/(?:bibliography|apply)\.rs
    | session/src/manager/(?:papers|proposals|mod|export)\.rs | session/src/slides/carry\.rs
    | session/tests/(?:bibliography|library|library_budget|manager|slides_reuse)\.rs
    | science/src/bib/ | science/src/complete\.rs | science/tests/ | host/tests/managers?\.rs | host/src/bibliography\.rs
    | convert/src/(?:docx|from_docx)/(?:bibliography|citations|numbers)\.rs | convert/src/from_docx/citations\.rs
    | convert/src/from_latex/(?:listed|biblatex|checks)\. | convert/src/from_latex/listed-entries
    | typeset/src/formatted\.rs | long_documents/numbers\.rs | doc/src/(?:edit/)?citations\.rs
    | python/decker/(?:document|records)\.py
}x;

# "Works" as a verb, and "work" as what a person or a program does: not for this script.
my $verb = qr{
      \b(?:[Ii]t|nIt|none|longer|reader\ copies|save|that|decker|which|what|who|this|nothing|clicker|still|also|macro|app|assistant|either|session|then|person
         |typing|decker\ works|DataFrame|macros|one|door|command|here\ only\ `add_entries`|host|module|project|window
         |engine|thread|tool|Typst|library|there|below|path|not\ whether\ it|document|on\ it|and\ goes\ on|Library)
      \ works\b(?!\ (?:of|cited|and\ the|have|has|are)\b)
    | \bworks\ (?:on|out|in|as|with|without|for|like|only|well|too|together|it|itself|around|here|there|by|at|the|while|today
         |through|alone|again|wherever|everywhere|inside|also|offline|until|after)\b
    | ``\ works\b | \bworks(?=[:;]\ |,\ do\ not) | \bWorks\ out\b | \bworks\.bib | \bworks/main | [wW]orks\ [cC]ited"
    | \bWhat\ works\b | \bhow\ it\ works | works\ what\b | \bhow\ [a-z]+\ works\b | \bworks\?
    | \bsame\ work\b | \brecords?\ of\ one\ work\b | \bonly\ when\ they\ are\ one\ work\b
    | \bdifferent\ work\b | \bentries\ are\ one\ work\b | \bare\ two\ works\b | \bis\ another\ work\b
    | \btitle\ is\ the\ work\b | \bthe\ work\ (?:is|of|on|appeared|on)\b | \bto\ work\b | \bwork\ (?:on|out|as|with|together|in|when|for)\b
    | \b(?:unsaved|lost|earlier|losing|their|your|further|Listing|does\ not|would|can|not|at|taken\ for|no)\ work\b
}x;

# One word, in code or in a sentence.
sub word {
    my ($word) = @_;
    return { work => 'entry', works => 'entries', Work => 'Entry', Works => 'Entries' }->{$word};
}

while ( my $line = <> ) {
    my $path = $ARGV;

    # The converters and the libraries: the module and what it holds is a bibliography.
    if ( $path =~ m{convert/src/(?:docx|from_docx)/} ) {
        $line =~ s/\bworks::Works\b/bibliography::Bibliography/g;
        $line =~ s/\bworks::/bibliography::/g;
        $line =~ s/\bmod works;/mod bibliography;/;
        $line =~ s/\{works, Importer\}/{bibliography, Importer}/;
        $line =~ s/`works(\.rs)?`/'`bibliography' . ( $1 \/\/ '' ) . '`'/ge;
        $line =~ s/\bself\.works\b/self.bibliography/g;
        $line =~ s/\bimporter\.works\b/importer.bibliography/g;
        $line =~ s/\bworks: /bibliography: /;
        $line =~ s/\blet works = bibliography::/let bibliography = bibliography::/;
        $line =~ s/^(\s+)works,$/$1bibliography,/;
        $line =~ s/\bWorks\b(?= \{| ?$)/Bibliography/g if $path =~ /bibliography\.rs$/ && $line !~ m{^\s*//};
        $line =~ s/\blet bibliography: Vec/let works: Vec/;
        $line =~ s/&mut self, bibliography: Vec/&mut self, works: Vec/;
    }
    if ( $path =~ m{convert/src/from_latex/} ) {
        $line =~ s/`works\.rs`/`listed.rs`/g;
        $line =~ s/\bmod works;/mod listed;/;
        $line =~ s/\bself\.works\b/self.listed/g;
        $line =~ s/^(\s+)works: /$1listed: /;
    }
    if ( $path =~ m{\.rs$} ) {
        $line =~ s/\bContent::Works\b/Content::Bibliography/g;
        $line =~ s/^    Works\(BibSource\)/    Bibliography(BibSource)/;
        $line =~ s/\bOpenLibrary::works\b/OpenLibrary::bibliography/g;
        if ( $path =~ m{session/src/manager/|host/src/manager/answers|decker-mcp/src/|decker/tests/mcp_library} ) {
            $line =~ s/\.works\(\)/.bibliography()/g;
            $line =~ s/\bpub fn works\(&self\)/pub fn bibliography(&self)/;
        }
        if ( $path =~ m{decker-session/src/(?:lib|bib_entries|manager/mod)\.rs|decker-host/src/(?:bibliography|messages|messages/\w+)\.rs} ) {
            $line =~ s/\bmod works;/mod bib_entries;/;
            $line =~ s/\bpub fn works\(/pub fn bib_entries(/;
            $line =~ s/\bfn work\(/fn row(/;
            $line =~ s/\.\.work\(/..row(/;
            $line =~ s/\bworks\.push\(work\(/entries.push(row(/;
            $line =~ s/\buse works::\{works,/use bib_entries::{bib_entries,/;
            $line =~ s/\bWork\b(?=[ {,;>]|$)/BibEntryRow/g if $line !~ m{^\s*//};
            $line =~ s/<Works>/<BibEntries>/g;
            $line =~ s/\bReply::Works\b/Reply::BibEntries/g;
            $line =~ s/\bWorks\b/BibEntries/g if $line !~ m{^\s*//};
        }
        $line =~ s/\bOffered::Work\b/Offered::Entry/g;
        $line =~ s/\buse decker_session::\{works\b/use decker_session::{bib_entries/;
        $line =~ s/(?<![\w.])works\((?=\w+\.document\(\))/bib_entries(/g;
        $line =~ s/\bcrate::works\b/crate::bib_entries/g;
        $line =~ s/\b(Call|Reply)::Works\b/$1::BibEntries/g;
        $line =~ s/for part in \["Works",/for part in ["BibEntries",/;
        $line =~ s/part == "Works"/part == "BibEntries"/;
        $line =~ s/"Outline", "Works"/"Outline", "BibEntries"/;
    }
    if ( $path =~ m{\.(?:ts|svelte|mjs)$} ) {
        $line =~ s{/wire/Works?"}{ $& =~ /Works/ ? '/wire/BibEntries"' : '/wire/BibEntryRow"' }ge;
        $line =~ s/"completion\.Work"/"completion.Entry"/;
        $line =~ s/"Works"/"BibEntries"/g;
        $line =~ s/kind: "Work"/kind: "Entry"/g;
        if ( $line !~ m{^\s*(?://|/?\*)} ) {
            $line =~ s/\bWorks\b(?=[ <>,;|\[\])]| \}|$)/BibEntries/g;
            $line =~ s/\bWork\b(?! of\b)(?=[ <>,;|\[\])]| \}|$)/BibEntryRow/g;
        }
    }
    $line =~ s/(?<=, |, ")Work(?=, |"[,\]]|$)/Entry/g if $path =~ m{python/decker/\w+\.py$};
    $line =~ s/_call\("Works"\)/_call("BibEntries")/ if $path =~ /\.py$/;
    $line =~ s/`((?:Call::)?)Works`/`$1BibEntries`/g;

    $line =~ s/(?<![A-Za-z0-9_])(?:$names)(?![A-Za-z0-9_])/$names{$&}/g;
    for my $part (@parts) {
        my ( $from, $to ) = @$part;
        ref $to ? $line =~ s/$from/$to->()/ge : $line =~ s/$from/$to/g;
    }

    if ( $path =~ m{write/e2e/bibliography} ) {
        $line =~ s/\bconst entry = "\@book/const written = "\@book/;
        $line =~ s/\.includes\(entry\), "the entry copied/.includes(written), "the entry copied/;
    }
    if ( $path =~ m{slides/carry\.rs$} ) {
        $line =~ s/\blet work = \|key/let entry_of = |key/;
        $line =~ s/\bwork\((?=key|entry)/entry_of(/g;
    }
    $line =~ s/\bfor work in (?=&?[a-z.]+ \{)/for entry in /g if $path =~ $about;

    # Names of tests, which are sentences.
    $line =~ s{\bfn (\w*work\w*)\b}{
        my $name = $1;
        $name =~ s/(?<![a-z])a_works?(?=_|$)/an_entry/g unless $name =~ /unsaved|earlier|with_work/;
        $name =~ s/_works(?=_|$)/_entries/g; $name =~ s/^works_/entries_/;
        $name =~ s/_(first|librarys)_work(?=_|$)/_$1_entry/g;
        $name =~ s/keywords_of_one_work|once_per_work/ my $m = $&; $m =~ s{work}{entry}r /e;
        "fn $name"
    }ge if $path =~ /\.rs$/;
    $line =~ s/\btest_the_works_and\b/test_the_entries_and/;

    # What is left: the plain words. First hide what is not about bibliographies.
    my @kept;
    $line =~ s/(?<!["\w])works(?=: (?:[A-Z&{]|\[(?:entry|work)\(|source|mut)|\?\.)/entries/g;
    $line =~ s/\b(the|[Cc]ited|many|copied|about|is|5,000|changes|library of|[Ll]ist of|keywords of|its|as|two)(?<!it )(?<!are two) works\b(?! what|\.bib|\/|")/$1 entries/g;
    $line =~ s/\bwork\b/entry/g if $line =~ /\bfor work in works\b/;
    $line =~ s{\bfor work in (&?)works\b}{for entry in $1entries}g;
    $line =~ s{^(\s*///) works(; `None`| the document already has)}{$1 entries$2};
    $line =~ s/$verb/push @kept, $&; "\x01$#kept\x02"/ge;
    $line =~ s/\b([aA]) work\b(?![-_])/$1n entry/g if $path =~ $about || $line !~ /\bput a work\b/;
    $line =~ s/\b([aA]n?|[oO]ne|[eE]ach|every|another|first|next|new|New|cited|key of the|as a) work\b(?![-_])/$1 entry/g;
    $line =~ s/(?<![\w-])(works|Works)(?![\w-])/word($1)/ge;
    $line =~ s/(?<![\w-])(work|Work)(?![\w-])/word($1)/ge if $path =~ $about;
    $line =~ s/\x01(\d+)\x02/$kept[$1]/g while $line =~ /\x01/;
    print $line;
}
