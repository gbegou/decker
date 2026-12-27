# Versions and working with others

## Versions

Save a version when you reach a point you may want to come back to: "sent to the group", "submitted".
Versions are kept inside the document file, so they travel with it.

Open the panel with **File, Versions**, say in a few words what changed if you like, and click
**Save version**.

![Two versions](../images/write-versions.png)

Each version in the list has two buttons:

- **Compare** shows what you've changed since then, as [tracked changes](review.md), and tells you how
  many changes it found.
- **Restore** puts the document back as it was. decker saves what you have now as a version first,
  so you can always change your mind.

Saving with Ctrl+S only writes the file. It doesn't make a version.

Stage has the same panel for presentations, but without **Sharing**. There, **Compare** lists the
[slides that changed](../stage/slides.md#versions).

## Working with others

Each of you works on your own copy, and the copies meet in a **shared place**. That can be a folder you
can all reach, such as a network drive or a synchronized folder, or a git repository.

**To share a document**, open the same panel, enter the folder or the repository's web
address under **Sharing**, and click **Share**. A repository's address has to start with `https://`: the `ssh` one
doesn't work.

**To join one**, choose **Join shared document…** on the start screen. Enter the folder or web address you were
given, click **Download copy…**, and choose where to save your copy.

From then on, you both use two buttons:

- **Send** gives your changes to the others. If you have unsaved changes, decker saves them as a
  version first.
- **Receive changes** brings theirs in, as tracked changes with their names. Accept or reject
  them, then send.

There's no need to take turns. If two of you changed the same passage, decker tells you, and shows
your co-author's wording as a tracked change: accept it, or reject it to keep yours.

If the repository asks you to sign in, enter your user name and an access token in the panel, then
click **Try again**.

Sometimes a document you receive already has a sharing address in it. decker shows you the address and
won't use it until you click **Use address**. Do that only if you know whose it is.

Ask everyone to fill in their name first, on the start screen or under **File, Settings…**. That's
how you'll know who changed what.

If you're writing a thesis together, you can keep [one file per chapter](chapters.md), so that each of
you works in your own.
