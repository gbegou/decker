# The rules of 06-remark-problem.sh, applied to each file given (see there).
use strict;
use warnings;

for my $file (@ARGV) {
  open(my $in, '<', $file) or die "$file: $!";
  my @lines = <$in>;
  close $in;
  my $before = join '', @lines;

  for (@lines) {
    # A remark is a kind of theorem, too: its name as data, and lists of such kinds.
    next if /"remark"|\bremark = |\\(begin|end)\{remark\}|\\remark|`remark`,|definitions, remarks|shape\.remark|\bA remark\.|\{Remark\}|remark-|: Remark\b/;

    # What notes a problem reports it.
    s/\bfn remark(|_once)\(/fn report$1(/g;
    s/\.remark(|_once)\(/.report$1(/g;
    s/feature silences its remarks/feature silences its warnings/;
    s/a count, a remark under a control/a count, a note under a control/;
    s/comes whole there, with a remark\./comes whole there, and is reported./;
    s/left out without a remark/left out without being reported/;
    s/is left out, with a remark/is left out and reported/;
    s/`None`, with a remark, when/`None`, with a problem reported, when/;
    s/its remarks are not made twice/its problems are not reported twice/;
    s/kinds of remarks made once/kinds of problems reported once/;
    s/The problem a remark of decker is/The problem a diagnostic of decker is/;
    s/every formula and remarks on each piece/every formula and reports each piece/;
    s/_formats_remark_on_them/_formats_report_them/g;
    s/\bcall `remark`/call `report`/g;

    s/\bRemarks\b/Problems/g;
    s/\bRemarked\b/HasProblems/g;
    s/\btoggleRemarks\b/toggleProblems/g;
    s/\bREMARKS\b/PROBLEMS/g;
    s/\bremarks_of\b/problems_of/g;
    s/\bdefinitions_remark\b/definitions_problem/g;
    s/\bcargo_remarks\b/cargo_problems/g;
    s/\bremarks\b/problems/g;
    s/\bA remark\b/A problem/g;
    s/\bremark\b/problem/g;
    s/\bRemark\b/Problem/g;
  }

  my $text = join '', @lines;
  next if $text eq $before;
  open(my $out, '>', $file) or die "$file: $!";
  print $out $text;
  close $out;
}
