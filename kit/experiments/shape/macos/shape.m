/* Stands for the shared program: a window, and a report of what the system takes the app for. */
#import <Cocoa/Cocoa.h>

@interface Shape : NSObject <NSApplicationDelegate>
@end
@implementation Shape
static void say(NSString *text) {
  NSString *log = NSProcessInfo.processInfo.environment[@"SHAPE_LOG"] ?: @"/tmp/shape.log";
  NSFileHandle *file = [NSFileHandle fileHandleForWritingAtPath:log];
  if (!file) {
    [NSFileManager.defaultManager createFileAtPath:log contents:nil attributes:nil];
    file = [NSFileHandle fileHandleForWritingAtPath:log];
  }
  [file seekToEndOfFile];
  [file writeData:[[text stringByAppendingString:@"\n"] dataUsingEncoding:NSUTF8StringEncoding]];
}
- (void)applicationDidFinishLaunching:(NSNotification *)note {
  NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(100, 100, 300, 200) styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
  [window makeKeyAndOrderFront:nil];
  NSRunningApplication *own = NSRunningApplication.currentApplication;
  say([NSString stringWithFormat:@"started: bundle %@, the system says %@ named %@, program %@", NSBundle.mainBundle.bundleIdentifier, own.bundleIdentifier, own.localizedName, own.executableURL.path]);
}
- (void)application:(NSApplication *)app openFiles:(NSArray<NSString *> *)files {
  say([NSString stringWithFormat:@"%@ was given %@", NSBundle.mainBundle.bundleIdentifier, [files componentsJoinedByString:@", "]]);
}
@end

__attribute__((visibility("default"))) int decker_main(int argc, char **argv) {
  @autoreleasepool {
    NSApplication *app = NSApplication.sharedApplication;
    app.activationPolicy = NSApplicationActivationPolicyRegular;
    Shape *shape = [Shape new];
    app.delegate = shape;
    [app run];
  }
  return 0;
}
