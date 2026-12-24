# Branding

The decker logo: a terrier (the Decker terrier) in front of a slide, with a D tile.
`decker_logo.py` draws it, with no dependency: the traced dog and the Montserrat ExtraBold
outlines of the lettering are embedded (Montserrat is under the SIL Open Font License, which
allows this).

| File | Use |
| --- | --- |
| `decker_icon.svg` | the detailed icon, 64 px and up |
| `decker_icon_small.svg` | the simplified icon, up to 64 px: taskbar, title bar, the small sizes of the `.ico` |
| `decker_lockup.svg`, `decker_lockup_dark.svg` | icon and wordmark, for light and dark backgrounds |

To draw the four files again, at the root of the repository:

```bash
python3 branding/decker_logo.py branding
```

The icons that the programs carry are in `kit/crates/decker/icons/`, a folder for each app: the same drawing for
Write, Stage and Talk, others for Library. `install_icons.py`, which made them from these files, **does not run
any more**: it writes in the folders of the first version of decker, which are gone. Until it is brought up to date,
an icon that changes is replaced by hand.
