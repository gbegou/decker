// The library the tests start from: made-up entries, written the way several programs write them.

/** Entries with a comment, an abbreviation, an unknown field, a missing one, and a copy. */
export const LIBRARY = `% My library since 2001

@string{jon = "Journal of Nowhere"}

@article{roe2001,
  author   = {Roe, Anna and Poe, Bo},
  title    = {Tidal bores in a narrow channel},
  journal  = jon,
  year     = 2001,
  volume   = {12},
  pages    = {1--20},
  doi      = {10.5555/tides.1},
  keywords = {tides, bores},
  abstract = {We follow a bore along a made-up channel and measure its height every ten steps.},
  comment  = {**For you**: the bore keeps $h_2 \\/ h_1 < 1.3$.

- Same channel as [@poe2002]
- The friction is *not* measured},
  x-shelf  = {B 12}
}

@book{poe2002,
  author    = {Poe, Bo},
  title     = {Channels of Made-Up Islands},
  publisher = {Nowhere Press},
  year      = 2002,
  keywords  = {channels}
}

@article{roe-copy,
  author = {Anna Roe and Bo Poe},
  title  = {Tidal Bores in a Narrow Channel},
  year   = {2001},
  number = {3},
  journal = jon
}

@inproceedings{doe1999,
  author   = {Doe, Émile},
  title    = {Écoulement d'un canal},
  keywords = {channel}
}
`;

/** Notations, two of which share a symbol. */
export const NOTATIONS = `version = 1
languages = ["en", "fr"]

[groups.flow]
title = { en = "Flow" }

[notations.Fr]
symbol = { typst = 'upright("Fr")', latex = '\\mathrm{Fr}' }
description = { en = "Froude number" }
group = "flow"

[notations.depth]
symbol = "h_1"
description = { en = "Depth of the water" }
units = "m"
group = "flow"

[notations.enthalpy]
symbol = "h_1"
description = { en = "Enthalpy" }

[acronyms.dns]
short = "DNS"
long = "direct numerical simulation"
`;

/** The smallest PDF with a line of text a reader finds. */
export function pdf(line) {
  const stream = `BT /F1 12 Tf 72 700 Td (${line}) Tj ET`;
  const objects = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
    `<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`,
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
  ];
  let text = "%PDF-1.4\n";
  const places = objects.map((object, rank) => {
    const at = text.length;
    text += `${rank + 1} 0 obj\n${object}\nendobj\n`;
    return at;
  });
  const table = text.length;
  text += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n${places.map((at) => `${String(at).padStart(10, "0")} 00000 n \n`).join("")}`;
  return `${text}trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${table}\n%%EOF\n`;
}
