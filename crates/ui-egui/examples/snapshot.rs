//! Renders the whole GridCraft window offscreen (wgpu, no window) to a PNG.
//!
//! `cargo run --release -p gridcraft-ui-egui --example snapshot -- [--sample sales] [--in file.xlsx]
//!  [--size 1440x900] [--scale 2] [--cmd 'id={json}']... [--tab Insert] [--dark] [--language en|es|zh|ja|ko|ru|pt|de|cs|fr|tr|vi]
//!  [--pane name] [--object id] [--dialog 'name={json}'] [--quick-analysis formatting|charts|totals|tables|sparklines] [--refedit key=A1:B2]
//!  [--hf-edit header|footer] [--toolbar] [--wps] [--embedded] [--accent '#RRGGBB'] out.png`
//!
//! `--refedit key=range` collapses the open dialog to its reference box `key`, then selects
//! `range` on the grid, as a person picking a range for that box does.
//! `--toolbar`: the NexusOffice layout (menu bar and one tool row); `--wps`: the NexusOffice layout in
//! the style of WPS Office (no title bar, one row of tabs, a flat command strip); `--embedded`: as
//! hosted in the NexusOffice window; `--accent`: a user accent colour.
//! `--select B5` selects a cell (or range) before drawing; `--region vi-VN|en-US` sets the regional
//! format apart from the language (NexusOffice, File › Options › Region).
//! `--ui-cmd 'id={json}'` runs an app command (`ui.backstage`…) before drawing; `--click LABEL` and
//! `--hover LABEL` act on the widget so named (in order) before the shot, to show an open menu.

use gridcraft_engine::Session;
use gridcraft_ui_egui::SheetApp;
use serde_json::json;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut sample = None;
    let mut input = None;
    let mut size = (1440.0f32, 900.0f32);
    let mut scale = 2.0f32;
    let mut cmds: Vec<String> = vec![];
    let mut tab = None;
    let mut dark = false;
    let mut pane: Option<String> = None;
    let mut chart: Option<u32> = None;
    let mut dialog: Option<String> = None;
    let mut language: Option<String> = None;
    let mut hf_edit: Option<String> = None;
    let mut toolbar = false;
    let mut wps = false;
    let mut embedded = false;
    let mut accent: Option<String> = None;
    let mut ui_cmds: Vec<String> = vec![];
    let mut select: Option<String> = None;
    let mut region: Option<String> = None;
    let mut pointer: Vec<(bool, String)> = vec![];
    let mut quick: Option<String> = None;
    let mut refedit: Option<String> = None;
    let mut out = "snapshot.png".to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--sample" => {
                i += 1;
                sample = args.get(i).cloned();
            }
            "--in" => {
                i += 1;
                input = args.get(i).cloned();
            }
            "--size" => {
                i += 1;
                if let Some((w, h)) = args.get(i).and_then(|s| s.split_once('x')) {
                    size = (w.parse().unwrap_or(1440.0), h.parse().unwrap_or(900.0));
                }
            }
            "--scale" => {
                i += 1;
                scale = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(2.0);
            }
            "--cmd" => {
                i += 1;
                if let Some(c) = args.get(i) {
                    cmds.push(c.clone());
                }
            }
            "--tab" => {
                i += 1;
                tab = args.get(i).cloned();
            }
            "--dark" => dark = true,
            "--toolbar" => toolbar = true,
            "--wps" => wps = true,
            "--embedded" => embedded = true,
            "--ui-cmd" => {
                i += 1;
                if let Some(c) = args.get(i) {
                    ui_cmds.push(c.clone());
                }
            }
            "--click" | "--hover" => {
                let click = args[i] == "--click";
                i += 1;
                if let Some(c) = args.get(i) {
                    pointer.push((click, c.clone()));
                }
            }
            "--select" => {
                i += 1;
                select = args.get(i).cloned();
            }
            "--region" => {
                i += 1;
                region = args.get(i).cloned();
            }
            "--accent" => {
                i += 1;
                accent = args.get(i).cloned();
            }
            "--pane" => {
                i += 1;
                pane = args.get(i).cloned();
            }
            // Selects a floating object of any kind by id (`--chart` is the older spelling).
            "--object" | "--chart" => {
                i += 1;
                chart = args.get(i).and_then(|s| s.parse().ok());
            }
            "--dialog" => {
                i += 1;
                dialog = args.get(i).cloned();
            }
            "--quick-analysis" => {
                i += 1;
                quick = args.get(i).cloned();
            }
            "--refedit" => {
                i += 1;
                refedit = args.get(i).cloned();
            }
            "--hf-edit" => {
                i += 1;
                hf_edit = args.get(i).cloned();
            }
            "--language" => {
                i += 1;
                language = args.get(i).cloned();
            }
            other => out = other.to_string(),
        }
        i += 1;
    }
    // Catalog the installed fonts first (the app scans in the background from its first frame), so
    // the workbook's fonts are drawn in their own faces, not a substitute.
    let _ = gridcraft_ui_egui::fonts::catalog();
    let mut session = Session::new();
    if let Some(p) = &input {
        session.execute("file.open", json!({"path": p})).expect("open");
    } else if let Some(s) = &sample {
        session.execute("file.new", json!({"sample": s})).expect("sample");
    } else {
        session.new_workbook();
    }
    for c in &cmds {
        let (id, p) = c.split_once('=').map(|(a, b)| (a.to_string(), serde_json::from_str(b).unwrap_or(json!({})))).unwrap_or((c.clone(), json!({})));
        if let Err(e) = session.execute(&id, p) {
            eprintln!("{id}: {e}");
        }
    }
    if let Some(r) = &select
        && let Err(e) = session.execute("selection.set", json!({"range": r}))
    {
        eprintln!("--select {r}: {e}");
    }
    let mut harness =
        egui_kittest::Harness::builder().with_size(egui::vec2(size.0, size.1)).with_pixels_per_point(scale).with_max_steps(32).wgpu().build_ui_state(
            move |ui, app: &mut SheetApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            {
                let mut app = SheetApp::new(session, Default::default());
                app.ui.dark = dark;
                app.toolbar = toolbar;
                app.wps = wps;
                app.embedded = embedded;
                app.ui.accent = accent;
                for c in &ui_cmds {
                    let (id, p) = c
                        .split_once('=')
                        .map(|(a, b)| (a.to_string(), serde_json::from_str(b).unwrap_or(json!({}))))
                        .unwrap_or((c.clone(), json!({})));
                    if let Err(e) = app.run(&id, p) {
                        eprintln!("{id}: {e}");
                    }
                }
                if let Some(code) = &language
                    && let Some(l) = gridcraft_ui_egui::i18n::Language::parse(code)
                {
                    app.ui.language = l;
                }
                if let Some(r) = &region
                    && let Err(e) = app.run("ui.region", json!({"value": r}))
                {
                    eprintln!("--region {r}: {e}");
                }
                if let Some(t) = tab {
                    app.ui.ribbon_tab = t;
                }
                app.grid.pane = pane;
                app.select_object_id(chart);
                if let Some(d) = &dialog {
                    let (name, p) =
                        d.split_once('=').map(|(a, b)| (a, serde_json::from_str(b).unwrap_or(json!({})))).unwrap_or((d.as_str(), json!({})));
                    app.open_dialog(name, p);
                }
                if let Some(name) = &quick {
                    use gridcraft_ui_egui::quick_analysis::Tab;
                    app.grid.quick_analysis.tab = match name.as_str() {
                        "charts" => Tab::Charts,
                        "totals" => Tab::Totals,
                        "tables" => Tab::Tables,
                        "sparklines" => Tab::Sparklines,
                        _ => Tab::Formatting,
                    };
                    if let Err(e) = gridcraft_ui_egui::quick_analysis::toggle(&mut app, Some(true)) {
                        eprintln!("quick analysis: {e}");
                    }
                }
                // Page Layout view: edit the first page's centre header (or footer) section.
                let active = app.session.active().and_then(|d| d.wb.active().cloned().map(|s| (d.wb.active_sheet(), s)));
                if let (Some(part), Some((si, sh))) = (&hf_edit, active) {
                    let zone = gridcraft_engine::paper::HfZone { footer: part == "footer", section: 1 };
                    gridcraft_ui_egui::paper_view::begin(&mut app, si, &sh, (0, 0), zone);
                }
                app
            },
        );
    // The workbook's installed fonts bind once the font scan is done; frames past the first few
    // apply them, so the snapshot shows them as the app does. NexusOffice: the WPS strip settles its
    // stacks' rows and folds its groups over a few more frames.
    harness.run_steps(if wps { 24 } else { 14 });
    for (click, label) in &pointer {
        use egui_kittest::kittest::Queryable;
        match harness.query_by_label(label) {
            Some(n) if *click => n.click(),
            Some(n) => n.hover(),
            None => eprintln!("no widget named {label:?}"),
        }
        harness.run_steps(if wps { 12 } else { 4 });
    }
    if let Some((key, range)) = refedit.as_deref().and_then(|r| r.split_once('=')) {
        let app = harness.state_mut();
        if let Some(mut d) = app.dialog.take() {
            d.collapse_to(app, key);
            app.dialog = Some(d);
        }
        app.session.execute("selection.set", json!({"range": range})).expect("select");
        harness.run_steps(8);
    }
    let img = harness.render().expect("render");
    img.save(&out).expect("save png");
    eprintln!("wrote {out} ({}x{})", img.width(), img.height());
}
