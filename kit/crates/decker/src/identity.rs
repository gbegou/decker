//! What makes each app one of its own for the system, though all are one program: its name in the
//! switcher of windows, its button in the taskbar, its icon, the folder where its web view keeps
//! its data.

use tauri::image::Image;
use tauri::utils::config::{Config, Csp};

use decker_mode::App;

/// The icon of the windows of an app.
fn icon(app: App) -> Image<'static> {
    match app {
        App::Write => tauri::include_image!("icons/write/icon.png"),
        App::Stage => tauri::include_image!("icons/stage/icon.png"),
        App::Talk => tauri::include_image!("icons/talk/icon.png"),
        App::Library => tauri::include_image!("icons/library/icon.png"),
    }
}

/// The port `npm run dev` serves the page of an app on (its `vite.config.ts` has the same).
fn port(app: App) -> u16 {
    match app {
        App::Write => 1420,
        App::Stage => 1421,
        App::Talk => 1422,
        App::Library => 1423,
    }
}

/// The address of the page of an app for a window, with a query (`panel=notations&session=1`): the pages
/// of all the apps are inside the program, each in its folder. While developing, each app has a
/// server of its own and its page is the first there.
pub fn page(app: App, query: &str) -> tauri::WebviewUrl {
    let folder = if tauri::is_dev() { String::new() } else { format!("{}/", app.word()) };
    let query = if query.is_empty() { String::new() } else { format!("?{query}") };
    tauri::WebviewUrl::App(format!("{folder}index.html{query}").into())
}

/// Tells the system which app this program is, before it has any window.
///
/// On Linux it is what the entry in the menu names in `StartupWMClass`. The other systems take it from
/// the file that was started: on Windows each app has a name of the program of its own
/// (`decker-write.exe`, see `kit/installer/windows.nsi`), on a Mac its bundle (`decker Write.app`).
pub fn announce(app: App) {
    #[cfg(target_os = "linux")]
    glib::set_prgname(Some(app.program()));
    #[cfg(not(target_os = "linux"))]
    let _ = app;
}

/// The settings of the program (`tauri.conf.json`), made those of one app.
pub fn context(app: App) -> tauri::Context {
    let mut context = every_app();
    context.set_default_window_icon(Some(icon(app)));
    let package = context.package_info_mut();
    package.name = app.name().to_string();
    adapt(context.config_mut(), app);
    context
}

/// Keeps of the settings what is one app's.
fn adapt(config: &mut Config, app: App) {
    config.identifier = app.identifier().to_string();
    config.product_name = Some(app.name().to_string());
    config.build.dev_url = format!("http://localhost:{}", port(app)).parse().ok();
    config.app.windows.retain(|window| window.label == app.word());
    for window in &mut config.app.windows {
        window.url = page(app, "");
    }
    // Only Talk plays videos from their files.
    config.app.security.asset_protocol.enable = app == App::Talk;
    if app == App::Talk {
        if let Some(Csp::DirectiveMap(policy)) = &mut config.app.security.csp {
            // The picture before a video, the video, and the video fetched whole where it cannot be streamed.
            for kind in ["img-src", "media-src", "connect-src"] {
                let sources = policy.entry(kind.to_string()).or_default();
                FILES_OF_TALK.into_iter().for_each(|source| sources.push(source));
            }
        }
    }
}

/// The addresses Tauri gives the files of the computer: the first on Linux and a Mac, the second on Windows.
const FILES_OF_TALK: [&str; 2] = ["asset:", "http://asset.localhost"];

/// What the build put in the program: the settings, the pages of all the apps, what their windows
/// may ask. Called once: each place that says it holds a copy of the pages.
// The macro of Tauri writes code that this lint would refuse.
#[allow(clippy::expect_used)]
fn every_app() -> tauri::Context {
    tauri::generate_context!()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a part of the policy of an app allows.
    fn allowed(app: App, kind: &str) -> String {
        let mut context: tauri::Context = every_app();
        adapt(context.config_mut(), app);
        let Some(Csp::DirectiveMap(policy)) = &context.config().app.security.csp else { panic!("no policy") };
        let sources: Vec<String> = policy.get(kind).cloned().map(Into::into).unwrap_or_default();
        sources.join(" ")
    }

    /// No window runs a script that did not come with the program, or reaches the network.
    #[test]
    fn what_a_window_may_load() {
        for app in [App::Write, App::Stage, App::Talk, App::Library] {
            assert_eq!(allowed(app, "default-src"), "'none'");
            assert_eq!(allowed(app, "script-src"), "'self'");
            let files = if app == App::Talk { " asset: http://asset.localhost" } else { "" };
            assert_eq!(allowed(app, "connect-src"), format!("'self' ipc: http://ipc.localhost{files}"));
            assert_eq!(allowed(app, "media-src"), format!("'self' blob:{files}"));
        }
    }
}
