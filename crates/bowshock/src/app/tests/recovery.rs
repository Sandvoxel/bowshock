//! Unsaved work survives a window that ends without quitting.

use crate::app::{env, App};

/// A window that edits the example and is dropped without quitting (a crash) leaves its recovery file; the next start in the same
/// recovery folder brings the edited rocket back, unsaved, with its undo history, and says so.
#[test]
fn unsaved_work_comes_back_at_the_next_start_after_a_crash() {
    let dir = std::env::temp_dir().join(format!("bowshock-app-recovery-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let env = || env::Env { recovery_dir: Some(dir.clone()), ..env::Env::for_tests() };
    {
        let mut app = App::launch_in(env(), true);
        app.ctx_mut().doc.edit("Rename rocket", |r| r.name = "Crashed".to_string());
        app.sync();
        app.ctx_mut().recovery.flush();
        // Dropped here without the quit that removes the file.
    }
    let app = App::launch_in(env(), false);
    let doc = &app.ctx().doc;
    assert_eq!(doc.rocket().name, "Crashed");
    assert!(doc.is_dirty());
    assert_eq!(doc.undo_label(), Some("Rename rocket"));
    let notice = app.ctx().notice.as_ref().map(|n| n.0.clone()).unwrap_or_default();
    assert!(notice.starts_with("Recovered unsaved changes to"), "{notice}");
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
}
