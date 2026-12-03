//! The worldview: whose borders the built-in countries and the basemap's world outline show
//! (Settings › Language › Worldview). Both views are built in; choosing one shows it at once.

use rustgis_engine::sample::{self, View, Worldview};

use crate::{RustGisApp, i18n};

/// A worldview's name in the interface language.
pub fn name(w: Worldview) -> &'static str {
    match w.name() {
        "China" => tl!("China"),
        "Default" => tl!("Default"),
        other => other,
    }
}

/// The worldview preference.
fn pref(app: &RustGisApp) -> &str {
    app.ui.worldview.as_str()
}

/// The view the preferences ask for.
pub fn wanted(app: &RustGisApp) -> View {
    sample::wanted_view(pref(app))
}

/// Applies the worldview preferences: shows the view at once, both being built in. An untouched
/// sample project's countries follow.
pub fn apply(app: &mut RustGisApp) {
    let before = sample::view();
    let after = sample::apply_view(pref(app));
    if after != before {
        if !sample::swap_countries(&mut app.session, before, after) && sample::holds_countries(&app.session, before) {
            // The project has changes or is saved: its sample countries stay as they are.
            app.session.notify(
                i18n::fmt(
                    "The basemap now shows the {view} worldview; the project's Countries layer keeps its borders",
                    &[("view", name(after.worldview))],
                ),
                false,
            );
        }
        app.map.invalidate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Choosing a worldview shows it at once: both views are built in, so nothing is downloaded.
    #[test]
    fn a_chosen_worldview_shows_at_once() {
        let mut app = RustGisApp::with_sample();
        app.run("ui.worldview", json!({"worldview": "china"})).unwrap();
        assert_eq!(app.ui.worldview, "chn");
        assert_eq!(sample::view(), sample::View::CHINA);
        app.run("ui.worldview", json!({"worldview": "default"})).unwrap();
        assert_eq!(app.ui.worldview, "default");
        assert_eq!(sample::view(), sample::View::WORLD);
        // Views that are not in this distribution, and values that are not codes, are refused.
        assert!(app.run("ui.worldview", json!({"worldview": "jpn"})).is_err());
        assert!(app.run("ui.worldview", json!({"worldview": "atlantis"})).is_err());
        assert!(app.run("ui.worldview", json!({"worldview": 7})).is_err());
        // `auto` applies the system's choice (the default's, in the tests).
        app.run("ui.worldview", json!({"worldview": null})).unwrap();
        assert_eq!(app.ui.worldview, i18n::AUTO);
        assert_eq!(sample::view(), sample::View::CHINA);
        // The view shown is the process's: leave it as the tests' `with_sample` sets it.
        sample::set_view(sample::View::WORLD);
    }
}
