# Branding

The decker logo: a terrier (the Decker terrier) in front of a slide, with a D tile.
`decker_logo.py` draws it, with no dependency: the traced dog and the Montserrat ExtraBold
outlines of the lettering are embedded (Montserrat is under the SIL Open Font License, which
allows this). `install_icons.py` makes the icons of the programs from its drawings.

| File | Use |
| --- | --- |
| `decker_icon.svg` | the detailed icon, 64 px and up |
| `decker_icon_small.svg` | the simplified icon, up to 64 px: taskbar, title bar, the small sizes of the `.ico` |
| `decker_lockup.svg`, `decker_lockup_dark.svg` | icon and wordmark, for light and dark backgrounds |

To draw the four files again, at the root of the repository:

```bash
python3 branding/decker_logo.py branding
```

Then, to make the icons of the programs from them (`npm ci` done in `kit/apps`, and a Chromium for Playwright):

```bash
python3 branding/install_icons.py
```

It writes `kit/crates/decker/icons/{write,stage,talk}/`, where the program and the installers take them: the same icon
for the three apps, with the simplified drawing up to 64 px. On 24 December 2026 it gave the pictures that are there,
pixel for pixel; some files differ by a few bytes, in how the PNG is packed. When the drawing did not change, drop what it wrote
with `git checkout kit/crates/decker/icons`.

decker Library has icons of its own, in `kit/crates/decker/icons/library/`: one for the app, one for a bibliography,
one for notations. Their drawings were not kept, only the pictures.
