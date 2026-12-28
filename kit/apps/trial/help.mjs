// What a tester reads to use a trial: every verb, in the words of somebody who sits at a screen.

/** The answer to `do help`. */
export const HELP = `You use decker's windows as a person does: you see pictures, and you click, type and drag.
Every call answers with a sentence, and with the path of a picture of the window. Look at the picture.
Places are x and y in the pixels of the picture, from its top left corner.

Windows
  open APP [FILE]             open write, stage, talk or library; with FILE, as by a double-click on it
       --folder FOLDER        where your files are (the first time; later calls remember it)
       --person NAME          another person, with their own program, settings and --folder
  windows                     the windows that are open; * is the one in front
  window NAME                 bring a window to the front
  resize WIDTH HEIGHT         make the window another size (1280 × 800 at first)
  close                       close the window in front

Eyes
  see [X Y WIDTH HEIGHT]      a picture of the window, or of a part of it
  read [X Y WIDTH HEIGHT]     the words of the interface that show there, with their places.
                              The pages and the slides are pictures: look at them with see
  under [X Y]                 what is under the pointer, with its tooltip
  menus                       the titles of the menus, and the open menu with its keys
  wait [WORDS]                wait until the window is still and the page typeset, or until WORDS show
       --for SECONDS          at most that long (60)

Hands
  click X Y                   click there
  click WORDS                 click what shows these words, or has this name (an icon has the name of its tooltip)
       --nth N                the Nth, when there are several    --near WORDS   the one closest to these words
       --double  --right  --shift  --ctrl
  menu TITLE ITEM             open a menu and choose in it
  pick OPTION                 choose in the list, or the box of colors, that a click has opened
  type TEXT                   type text where the caret is
  press KEY [KEY…]            press keys: Enter, Tab, Ctrl+S, Shift+ArrowLeft
  drag X Y X Y                press, move and let go     --shift  --ctrl
  move X Y                    move the pointer there
  scroll X Y DOWN             turn the wheel there, by that many pixels (negative: up)

Files
  choose [PATH]               answer the box that asks for a file. Without PATH, the name it proposes, in your folder
       --new                  the file does not exist yet
  cancel                      close that box without an answer
  answer yes|no               answer another question of the system
  drop FILE… X Y              let files go there, dragged from the file manager

Notes
  note TEXT                   keep a remark in the log
  fault TEXT                  keep a fault in the log: what you expected, and what happened
  stop                        end the trial. The log is index.html, in the folder of the trial

--in WINDOW, with any verb, brings that window to the front first.
Words with spaces go between quotes: click "New slide".
A path that is not absolute starts in your folder.`;
