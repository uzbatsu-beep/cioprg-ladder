#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod acceptance;
mod app;
mod document;
mod engineering;
mod help;
mod ladder;
mod panels;
mod theme;
mod workspace;
mod project;
mod project_report;
mod trace;
mod compare;
mod impact;

use eframe::egui;
fn main() -> eframe::Result {
    let mut args=std::env::args_os().skip(1);
    let first=args.next();
    if first.as_deref()==Some(std::ffi::OsStr::new("--audit")){
        let (Some(input),Some(output))=(args.next(),args.next())else{std::process::exit(2);};
        if args.next().is_some(){std::process::exit(2);}
        let report=match acceptance::inspect(std::path::Path::new(&input)){Ok(r)=>r,Err(_)=>std::process::exit(2)};
        if engineering::write_new(std::path::Path::new(&output),"txt",&report.text).is_err(){std::process::exit(2);}
        std::process::exit(if report.passed{0}else{1});
    }
    let library=first.as_deref()==Some(std::ffi::OsStr::new("--library"));
    let initial=if library{None}else{first.map(std::path::PathBuf::from)};
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([800.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native("cioprg-ladder NEXT", options, Box::new(move |cc| {
        Ok(Box::new(app::App::new(cc, initial,library)))
    }))
}
