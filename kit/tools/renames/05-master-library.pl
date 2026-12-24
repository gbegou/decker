# The rules of 05-master-library.sh, applied to each file given (see there).
use strict;
use warnings;
undef $/;

for my $file (@ARGV) {
  open(my $in, '<', $file) or die "$file: $!";
  my $text = <$in>;
  close $in;
  my $before = $text;

  $text =~ s/\bMasterKind\b/LibraryKind/g;
  $text =~ s/\bMasterText\b/LibraryText/g;
  $text =~ s/\bMaster</LibraryFile</g;
  $text =~ s/\bMaster::/LibraryFile::/g;
  $text =~ s/\bMaster \{/LibraryFile {/g;
  $text =~ s/\bMaster(?=, )/LibraryFile/g;
  $text =~ s/\bcrate::master\b/crate::library_file/g;
  $text =~ s/\b(mod|use) master\b/$1 library_file/g;
  $text =~ s/\bmaster\.(rs|bib|toml)\b/$1 eq 'rs' ? 'library_file.rs' : "library.$1"/ge;
  $text =~ s/^(\s+)master: /$1file: /gm;
  $text =~ s/\bLibrary \{ master: /Library { file: /g;
  $text =~ s/\bNotationLibrary \{ master: /NotationLibrary { file: /g;
  $text =~ s/\bself\.master\b/self.file/g;
  $text =~ s/%( )master\b/%$1library/g;

  # In words. A line may end between two of them.
  my $gap = qr{\s+(?://[/!]?\s+|\*\s+)?};
  $text =~ s/\bmaster($gap)notations($gap)file\b/notation$1library$2file/g;
  $text =~ s/\bnotation(${gap})library file\b/notation$1library/g;
  $text =~ s/\bmaster notations\b/notation library/g;
  $text =~ s{ master($gap)(librar(?:y|ies))\b}{my ($between, $name) = ($1, $2); (index($between, "\n") < 0 ? ' ' : $between) . $name}ge;
  $text =~ s/\bmaster($gap)files\b/library$1files/g;
  $text =~ s/\bmaster($gap)file\b/library$1file/g;
  $text =~ s/\bmaster($gap)`/library$1`/g;
  $text =~ s/\bMasters?($gap)file\b/Library$1file/g;
  $text =~ s/\bthe person's own library library\b/the person's own library/g;
  # What is left is a variable.
  $text =~ s/(?<!['`-])\bmaster\b(?!['`])/library/g;

  next if $text eq $before;
  open(my $out, '>', $file) or die "$file: $!";
  print $out $text;
  close $out;
}
