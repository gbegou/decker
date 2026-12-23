/* The tiny program of each .app: it loads the one shared program and hands it the control.
 *
 * It is the bundle's own program, so the system sees the app it belongs to (its name, its icon, its
 * place in the Dock, the files it opens), while everything else is in the library, once. */
#include <dlfcn.h>
#include <libgen.h>
#include <mach-o/dyld.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/param.h>

/* Where the library may be, from the folder of this program: in this bundle, in the bundle beside. */
static const char *places[] = {
    "../Frameworks/libshape.dylib",
    "../../../shape Write.app/Contents/Frameworks/libshape.dylib",
};

int main(int argc, char **argv) {
  char path[MAXPATHLEN], real[MAXPATHLEN], place[2 * MAXPATHLEN];
  uint32_t size = sizeof path;
  /* As a program of Rust does: writing to a closed pipe is an error, not the end. */
  signal(SIGPIPE, SIG_IGN);
  if (_NSGetExecutablePath(path, &size) != 0 || !realpath(path, real)) return 1;
  const char *folder = dirname(real);
  for (size_t i = 0; i < sizeof places / sizeof *places; i++) {
    snprintf(place, sizeof place, "%s/%s", folder, places[i]);
    void *library = dlopen(place, RTLD_NOW | RTLD_LOCAL);
    if (!library) {
      fprintf(stderr, "launcher: %s\n", dlerror());
      continue;
    }
    int (*start)(int, char **) = (int (*)(int, char **))dlsym(library, "decker_main");
    if (start) return start(argc, argv);
  }
  fprintf(stderr, "launcher: no shared program\n");
  return 1;
}
