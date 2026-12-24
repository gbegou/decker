# The rules of 04-turn.sh, applied to each file given (see there).
use strict;
use warnings;

for my $file (@ARGV) {
  open(my $in, '<', $file) or die "$file: $!";
  my @lines = <$in>;
  close $in;
  my $before = join '', @lines;

  for (@lines) {
    # A test whose picture has the name the whole takes here.
    s/ElementKind::Picture\(flipped\) = &mirrored\b/ElementKind::Picture(drawn) = &mirrored/;
    s/assert!\(flipped\.flip_horizontal\)/assert!(drawn.flip_horizontal)/ if $file =~ m{decker-slides/tests/edit\.rs$};
    # Names that can mean nothing else.
    s/\bturnedBy\b/rotatedBy/g;
    s/\bresizedTurned\b/resizedRotated/g;
    s/\bunturn(ed)?\b/$1 ? 'unrotated' : 'unrotate'/ge;
    s/"builds\.turns"/"builds.rotates"/g;
    s/\bTurned\b(?=[;,>\[ ](?!by half|half|a quarter|round|sideways|upright|off|on\b)|\)|\[)/Rotated/g;

    # One thing made into another, a feature on or off, one's turn, the next slide: other verbs.
    next if /\b[Tt]urn(s|ed|ing)?\b.*\binto\b/ || /\binto\b.*\bturn(s|ed)? back\b/;
    next if /\b[Tt]urn(s|ed|ing)?\b (it |them |[a-z]+ )?(on|off)\b/ || /[Tt]urns \w+( and \w+)? off/;
    next if /\bin (its |their )?turns?\b|\bby turns\b|\b[Ee]ach turn\b|more turns|type: "turn"|case "turn"|\bturn\?|turns (the |\w+ )?(maybe|lines)|turns -0|\.turn\(1|\.turn\(-1/;
    next if /Lets `\?` turn|turns? (a stroke|a count|an? [`a-z]* ?number|the$|pixels|problems|decker's|"maybe)/;
    next if /two hundred slides|slide\(s\) turned|let turning|\{turning|turning <|sideways|Two questions/;

    next if /\bTurns [a-z ]+ on(,| or) /;
    # A file about curves: one that turns back is not rotated.
    next if $file =~ m{edit/path\.rs$} && /\bturns?\b( back|\()/;
    s/\bturned over\b/flipped/g;
    s/groups; turns\./groups; rotations./;
    s/Move, grow, turn \|/Move, grow, rotate |/;
    s/to turn what is drawn/to rotate what is drawn/;

    s/\bA turned\b/A rotated/g;
    s/\ba (quarter|half) turn\b/a $1 turn/g;
    # A quarter turn and a half turn are what one says of an angle.
    s/(?<!quarter )(?<!half )\bturns(?=\b)/rotates/g;
    s/\bTurns\b/Rotates/g;
    s/\bturned\b/rotated/g;
    s/\bTurned\b/Rotated/g;
    s/\bturning\b/rotating/g;
    s/_turned\b/_rotated/g;
    s/\bturned_/rotated_/g;
    s/_turned_/_rotated_/g;
    s/_and_turns\b/_and_rotates/g;
    s/says_its_turn/says_its_rotation/g;
    s/\bTurning\b/Rotating/g;

    # In PowerPoint's files, how a frame is rotated and flipped: one value.
    if ($file =~ m{pptx/}) {
      s/\bChange::Turn\b/Change::Rotate/g;
      s/^(\s+)Turn\(f64\)/$1Rotate(f64)/;
      s/\bTurn\b/Orientation/g;
      s/\bturn\b(?=\.|:|,| =|\)| ?\}|\]|;)/orientation/g if $file !~ m{pptx/builds\.rs$|tests_elements\.rs$};
    }
    # The noun is an angle or a movement; what is left is the verb.
    s/(\b(?:its|the|a|A|own|no|Its|The|new|and|or)) turn\b(?!ed|ing)(?= and| is|,|;|\.|:| of| at| as| away| or|$|\))/$1 rotation/g;
    s/\bWithout a turn\b/Without a rotation/g;
    s/size, turn\b/size, rotation/g;
    s/place, turn\b/place, rotation/g;
    s/place and turn\b/place and rotation/g;
    s/place or turn\b/place or rotation/g;
    s/size and turn\b/size and rotation/g;
    s/(?<!quarter )(?<!half )(?<!`)\bturn\b(?=( it| them| what| the| an| elements| with| back| by|,|\*\*))/rotate/g;
    if ($file =~ m{python/}) {
      s/\bturn=/rotation=/g;
      s/=turn\b/=rotation/g;
      s/\bturn: float/rotation: float/g;
      s/``turn``/``rotation``/g;
      s/height, turn\)/height, rotation)/g;
      s/height or turn\b/height or rotation/g;
    }
    if ($file =~ m{\.(ts|svelte)$}) {
      s/\bconst turn = /const rotation = /g if $file =~ /PathLayer/;
      s/transform=\{turn\}/transform={rotation}/g;
      s/\bfunction turn\(/function rotate(/g;
      s/=\{turn\(/={rotate(/g;
      s/\bconst turn = \(id/const rotate = (id/g;
      s/^(\s+)turn\("rotate/$1rotate("rotate/;
      s/\bturn: number\b/rotation: number/g;
      s/\(turn \* Math/(rotation * Math/g;
    }
    # A mirror is not needed to flip; what is distributed has equal gaps.
    if ($file !~ m{Notes\.svelte$|spelling\.test|slides/pages\.ts$|test_wire\.py$} && !/These mirror the model/) {
      s/\bmirror_(rect|kind|point)\b/flip_$1/g;
      s/\bCommand::Mirror\b/Command::Flip/g;
      s/^(\s+)Mirror\(Axis\)/$1Flip(Axis)/;
      s/type: "Mirror"/type: "Flip"/g;
      s/"Mirror"/"Flip"/g;
      s/\bmirrored\b/flipped/g;
      s/\bMirrored\b/Flipped/g;
      s/\bmirroring\b/flipping/g;
      s/\bMirrors\b/Flips/g;
      s/\bmirrors\b/flips/g;
      s/\b(in|of) a mirror\b/$1 a looking glass/g;
      s/\bmirror\b/flip/g;
      s/\bin a looking glass\b/in a mirror/g;
      s/elements_are_mirrored/elements_are_flipped/g;
      s/an_arrow_mirrored/an_arrow_flipped/g;
      s/masked_mirrored_and/masked_flipped_and/g;
      s/path_mirrored_twice/path_flipped_twice/g;
      s/\bSpreads( elements)? out\b/'Distributes' . ($1 || '')/ge;
      s/\b[Ss]preading( out)?\b/distributing/g;
      s/^\/\/! them out, /\/\/! them, /;
      s/\bspreads the elements\b/distributes the elements/g;
      s/\bboxes spread evenly\b/boxes distributed/g;
      s/\bfn spread\(/fn distributed(/g;
      s/\bOk\(spread\(/Ok(distributed(/g;
    }
  }

  my $text = join '', @lines;
  next if $text eq $before;
  open(my $out, '>', $file) or die "$file: $!";
  print $out $text;
  close $out;
}
