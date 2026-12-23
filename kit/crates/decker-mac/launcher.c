/* The small program of each app of decker on a Mac. It loads the one library the four apps share and
 * hands it the control (src/lib.rs says why). It is the program of the bundle, so macOS sees the app
 * it belongs to: its name, its icon, its place in the Dock, the files it opens.
 *
 * Compiled by kit/installer/macos.mjs. In C, because loading a library and calling into it is
 * `unsafe` in Rust, and is all this does. */
#include <dlfcn.h>
#include <libgen.h>
#include <limits.h>
#include <mach-o/dyld.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

/* The library, in the bundle that has it. */
#define INSIDE "Contents/Frameworks/libdecker_mac.dylib"

/* Says why the app does not open: in a terminal, and in a small window of the system, but not in a
 * test, where nobody would close it. */
static void say(const char *sentence) {
  fprintf(stderr, "%s\n", sentence);
  const char *driven = getenv("DECKER_DRIVEN");
  if (driven && strcmp(driven, "1") == 0) return;
  /* The sentence is an argument of the script, not a part of it. */
  execl("/usr/bin/osascript", "osascript", "-e", "on run words", "-e", "display alert (item 1 of words)", "-e",
        "end run", sentence, (char *)NULL);
}

int main(void) {
  char path[PATH_MAX], own[PATH_MAX], place[2 * PATH_MAX];
  uint32_t size = sizeof path;
  /* As a program of Rust does: writing to a closed pipe is an error, not the end. */
  signal(SIGPIPE, SIG_IGN);
  if (_NSGetExecutablePath(path, &size) != 0 || !realpath(path, own)) return 1;

  /* Four folders up from the program: where the app is, beside the others. */
  char *beside = own;
  for (int up = 0; up < 4; up++) beside = dirname(strdup(beside));
  const char *home = getenv("HOME");
  char mine[PATH_MAX];
  snprintf(mine, sizeof mine, "%s/Applications", home ? home : "");
  /* decker Write is looked for beside this app (or is this app), then where apps are kept. */
  const char *folders[] = {beside, "/Applications", mine};

  for (size_t i = 0; i < sizeof folders / sizeof *folders; i++) {
    snprintf(place, sizeof place, "%s/decker Write.app/" INSIDE, folders[i]);
    if (access(place, R_OK) != 0) continue;
    void *library = dlopen(place, RTLD_NOW | RTLD_LOCAL);
    int (*start)(void) = library ? (int (*)(void))dlsym(library, "decker_main") : NULL;
    if (start) return start();
    fprintf(stderr, "decker: %s\n", dlerror());
  }
  say("Could not open the app. It needs decker Write, which holds the parts the apps share. Put decker Write in the "
      "same folder or in Applications, then open the app again.");
  return 1;
}
