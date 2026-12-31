# Layouts and themes

A **theme** sets how your whole talk looks: fonts, colors, background, logo, footer. A **[layout](../glossary.md#layout)** is a type of slide that
uses the theme, such as "Title slide" or "Title and content". When you change a theme or a layout, every slide that uses
it changes too.

To edit them, choose **Slide, Edit layouts and themes**. You'll see them where your slides were. When you're done, click **Return to slides** above the list, or press **Esc**.

![Editing a layout](../images/stage-layouts.png)

- To put a logo, a line or some text on many slides, add it to a **theme** or a **layout**. It shows behind each
  slide's own content.
- The dashed boxes are **placeholders**: they mark where a slide's title and text go. Move them in the panel, under
  **Placeholders**, and add more with **+ Title**, **+ Subtitle** and **+ Text**. Your slides follow, except where you've
  moved a text yourself.
- A layout starts out with its theme's formatting and placeholder positions. Whatever you change
  in the layout itself stops following the theme. To undo that for a placeholder, click **Reset to theme**.
- **Variables** are filled in on each slide: `{{slide}}` becomes the [slide number](slides.md#slide-numbers), and `{{section}}` the section.
  `{{presentation}}` is your talk's title and `{{date}}` its date. Here are [all of them](../slide-source.md#variables).
- Under **Style**, you set the font, the size, the colors and the background. The theme's **Text size** applies to text and
  formulas; tables are a quarter smaller. Titles have their own size, under **Placeholders**.
- To put more room between paragraphs or lines on every slide, set **Space before**, **Space after** and **Line
  spacing** under **Placeholders**.
- For lists, **Placeholders** also has the **Bullet sign** (`▪`, `→`…), and the size and sign for the second
  level.

To start another one, click **New layout** or **New theme**.

## Theme colors

A theme has a **Text color**, an **Accent color**, a **Quiet color** (for footers and subtitles), a **Background**, and up
to five **Other colors**. Wherever you choose a color, these come first, as small squares:

![The theme colors in a shape's panel](../images/stage-colors.png)

- Anything with one of these colors **follows the theme**. If you change the accent, for example, your shapes, section
  titles and table headers change with it.
- To pick a color that never changes, use **Other color**, after the squares.
- Slides from PowerPoint may use a lighter or darker shade of a theme color. It follows the theme too, and appears after
  the squares as long as you use it.
- On a slide with its own background, theme text that would be hard to read turns white or black. decker doesn't change
  text you've colored yourself.

These are also the theme colors in PowerPoint, whether you import a file or export one.

## Changing the font

New presentations use **Fira Sans**, which is easy to read on a screen, and Fira Math for formulas. To use something else,
click a theme in the list of layouts and themes and choose another **Font**. You can pick any font that comes with
decker, or add your own to the presentation's `fonts` folder.

## Choosing a layout for a slide

Click **Layout** at the top of the slide's panel and pick one of the pictures. From the keyboard, use the arrow keys, or
type a name's first letter.

Your text moves to where the new layout wants it, unless you've placed it yourself. To put everything where the layout
wants it, click **Reset to layout**, under **Layout**.

![Choosing a slide layout from the pictures](../images/stage-layout-choice.png)

You'll see the same pictures when you add a slide with **New slide** from another slide's **⋯** button.

## Sharing layouts

To give your lab a common look, choose **Slide, Save layouts…**. This writes a `.dkl` file with your layouts and
themes and no slides.

To use one, open your presentation and choose **Apply layouts…**. You can choose a `.dkl` file or any other
presentation, such as a colleague's talk. Your slides keep their content, and the text moves to where the new layouts want
it, except where you've placed it yourself.

To start a new talk with those layouts, choose **New from layouts…** on the start screen, or open the `.dkl` file with
**Open…**.
