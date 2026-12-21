use super::*;
fn example() -> Batch {
    let mut b = Batch::default();
    for n in 0..50usize {
        let name = if n == 49 {
            "Mezcla final.wav".to_owned()
        } else {
            format!("Sesión {:02}.flac", n + 1)
        };
        b.rows.push(Entry {
            key: Key::Cache(cleanup::Group::Temp, SystemTime::UNIX_EPOCH, None),
            path: PathBuf::from(r"D:\Audio\Estudio").join(name),
            size: 1_242_663 + 163_521 * n as u64,
            stamp: 1_739_528_500 + n as i64 * 7200,
        });
    }
    b
}
#[test]
fn results_and_confirmation_are_scoped_to_the_current_list() {
    let (mut app, _) = App::new();
    app.page = Clean;
    let r = &mut app.care.reports[Source::Caches as usize];
    r.batch = Some(example());
    r.filter();
    assert_eq!(r.visible[0], 49);
    assert!(r.chosen.is_empty());
    let _ = app.care_update(Action::SelectPage);
    assert_eq!(app.care.reports[2].chosen.len(), PAGE);
    let _ = app.care_update(Action::SelectGroup(0));
    assert_eq!(app.care.reports[2].chosen.len(), 50);
    let _ = app.care_update(Action::Run(Command::Clean));
    assert!(app.care.confirming() && !app.care.running());
    let _ = app.care_update(Action::Cancel);
    assert!(!app.care.confirming());
    let _ = app.care_update(Action::Query("mezcla".into()));
    assert_eq!(app.care.reports[2].visible, [49]);
    assert!(app.care.reports[2].chosen.is_empty());
    let _ = app.care_update(Action::Confirm);
    assert!(!app.care.running());
    let _ = app.care_update(Action::Query(String::new()));
    let _ = app.care_update(Action::Sort);
    assert_eq!(app.care.reports[2].visible[0], 0);
    let _ = app.care_update(Action::Page(9999));
    assert_eq!(app.care.reports[2].current().len(), 50 - PAGE);
    let _ = app.care_update(Action::Forget);
    assert!(app.care.reports[2].batch.is_none());
}

#[test]
fn reads_memory_and_limits_volume_input() {
    let snapshot = cleanup::memory(false).unwrap();
    assert!(snapshot.total > 0 && snapshot.available <= snapshot.total);
    let mut state = State::default();
    for s in ["a", "D:", "e:\\"] {
        state.drive = s.into();
        assert_eq!(
            state.letter().unwrap(),
            s.chars().next().unwrap().to_ascii_uppercase()
        )
    }
    for s in ["", "\\\\server", "D:folder", "1", "🍕"] {
        state.drive = s.into();
        assert!(state.letter().is_none())
    }
}

#[cfg(windows)]
#[test]
#[ignore = "Measures only the isolated AERO test process working set"]
fn trim_current_process_only() {
    let m = cleanup::memory(true).unwrap();
    assert!(m.trim && m.total > 0 && m.before > 0);
    println!("test process bytes {} -> {}", m.before, m.now);
}

#[cfg(windows)]
#[test]
fn care_screens() {
    use iced_runtime::{
        core::{Rectangle, mouse, renderer},
        user_interface::{Cache, UserInterface},
    };
    use iced_tiny_skia::graphics::Viewport;
    let (mut app, _) = App::new();
    app.prefs = model::Settings::default();
    app.prefs.tutorial = false;
    app.prefs.expanded = true;
    app.care.ram = Some(Memory {
        before: 64210000,
        now: 64210000,
        available: 10502928384,
        total: 17179869184,
        trim: false,
    });
    for (page, name) in [
        (Clean, "clean"),
        (Recover, "disk"),
        (Recover, "bin"),
        (Recover, "small"),
    ] {
        let small = name == "small";
        app.size = if small {
            Size::new(840., 590.)
        } else {
            Size::new(1140., 765.)
        };
        app.prefs.expanded = !small;
        app.page = page;
        app.care.source = if name == "disk" {
            Source::Disk
        } else {
            Source::Bin
        };
        let r = &mut app.care.reports[0];
        let mut sample = example();
        sample.rows.truncate(6);
        for (n, item) in sample.rows.iter_mut().enumerate() {
            item.key = Key::Bin(n.to_string().into(), n as u64);
        }
        r.batch = Some(sample);
        r.filter();
        r.chosen.insert(4);
        r.selection_bytes = r.size();
        let mut ren =
            iced::Renderer::Secondary(iced_tiny_skia::Renderer::new(FONT, iced::Pixels(16.)));
        let mut ui = UserInterface::build(app.view(), app.size, Cache::new(), &mut ren);
        ui.draw(
            &mut ren,
            &app.theme(),
            &renderer::Style {
                text_color: app.ink().text,
            },
            mouse::Cursor::Unavailable,
        );
        if let Ok(dir) = std::env::var("AERO_SNAPSHOT_DIR") {
            let iced::Renderer::Secondary(r) = &mut ren else {
                panic!()
            };
            let (w, h) = (app.size.width as u32, app.size.height as u32);
            let mut pix = tiny_skia::Pixmap::new(w, h).unwrap();
            let mut mask = tiny_skia::Mask::new(w, h).unwrap();
            r.draw(
                &mut pix.as_mut(),
                &mut mask,
                &Viewport::with_physical_size(Size::new(w, h), 1.),
                &[Rectangle::with_size(app.size)],
                iced::Color::TRANSPARENT,
            );
            image::save_buffer(
                PathBuf::from(dir).join(format!("{name}.png")),
                pix.data(),
                w,
                h,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
    }
}
