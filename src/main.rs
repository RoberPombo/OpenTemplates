slint::include_modules!();

use slint::{Model, ModelRc, VecModel};
use std::rc::Rc;

fn main() -> Result<(), slint::PlatformError> {
    let app = AppWindow::new()?;

    let workspaces = Rc::new(VecModel::from(vec![
        WorkspaceItem {
            name: "opentemplates".into(),
            detail: "main · listo".into(),
            active: true,
        },
        WorkspaceItem {
            name: "docs".into(),
            detail: "en pausa".into(),
            active: false,
        },
    ]));
    app.set_workspaces(ModelRc::from(workspaces.clone()));
    app.set_selected_index(0);

    let weak = app.as_weak();
    app.on_select_workspace(move |index| {
        if let Some(app) = weak.upgrade() {
            app.set_selected_index(index);
        }
    });

    let weak = app.as_weak();
    app.on_create_workspace(move || {
        if let Some(app) = weak.upgrade() {
            let name = app.get_new_name().trim().to_string();
            if name.is_empty() {
                return;
            }
            let index = workspaces.row_count() as i32;
            workspaces.push(WorkspaceItem {
                name: name.into(),
                detail: "nuevo".into(),
                active: false,
            });
            app.set_selected_index(index);
            app.set_new_name("".into());
        }
    });

    app.on_open_settings(|| {
        eprintln!("ajustes: pendiente de migrar");
    });

    app.run()
}
