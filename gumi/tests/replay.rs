use gumi::*;
#[test]
fn upstream_trajectory() {
    let mut pet = Kitten::default();
    let mut cat = Cat::default();
    let mut seen = std::collections::BTreeSet::new();
    let mut pixels = vec![0; 251 * 251 * 4];
    let export = std::env::var_os("GUMI_FRAMES");
    let mut queued = false;
    let mut yarn = false;
    for i in 0..680 {
        let x = match i {
            0..=14 => 200. + i as f64 * 8.,
            15..=29 => 312. + ((i - 14) as f64 * 21.125).round_ties_even(),
            262..=291 => 570. + (70. * ((i - 262) as f64 * 1.05).sin()).round_ties_even(),
            _ => 650.,
        };
        let f = FrameInput {
            time: 1. + i as f64 * 0.04,
            dt: 0.04,
            x,
            y: 410.,
            width: 1920.,
            height: 1080.,
            unit: 1.16f32 as f64,
            press: match i {
                65 => 1,
                84 => 2,
                105 => 3,
                _ => 0,
            },
            scroll: if i == 126 { 120 } else { 0 },
            volume: matches!(i, 37 | 345 | 467) as i32,
            grab: (437..463).contains(&i),
            busy: (482..502).contains(&i),
            fast_rest: true,
            reset: i >= 512 && (i - 512) % 24 == 0,
            demo: if i == 330 {
                "spinFall"
            } else if i >= 512 && (i - 512) % 24 == 2 {
                "sit"
            } else {
                ""
            },
            ..Default::default()
        };
        pet.step(f);
        if i == 516 {
            // Symmetric hind paws should step in the same order as the original.
            assert!((pet.pose.bl.y - 2.87064066335766).abs() < 1e-6);
        }
        if (65..126).contains(&i) {
            assert_eq!(
                pet.hit,
                match i {
                    69 => 1,
                    88 => 2,
                    110 => 3,
                    _ => 0,
                },
                "frame {i}"
            );
        }
        seen.insert(pet.state);
        queued |= i > 345 && i < 437 && pet.voice;
        yarn |= pet.ball;
        let coat = if i >= 512 {
            (i - 512) / 24
        } else {
            (i >= 157) as usize
        };
        cat.draw(&pet, coat, 1.16, f.time, 251, &mut pixels);
        assert!(
            pet.pose.head.is_finite()
                && pixels.chunks_exact(4).filter(|p| p[3] > 128).count() > 500,
            "frame {i}"
        );
        if let Some(dir) = &export {
            std::fs::write(
                std::path::Path::new(dir).join(format!("{i:03}.rgba")),
                &pixels,
            )
            .unwrap();
        }
    }
    for action in "idle walk run pawLeft pawRight pawBoth stretch loading roll meow purr360 spinFall sit lieDown sleep wake".split_whitespace(){
 assert!(seen.contains(action),"{action} missing in {seen:?}");
}
    assert!(queued && yarn);
}

#[test]
fn extra_gestures_and_density_changes() {
    let mut cat = Cat::default();
    for action in [
        "pounce",
        "knead",
        "wash",
        "earScratch",
        "peekBug",
        "startle",
        "sleep",
        "loading",
    ] {
        let mut pet = Kitten::default();
        let mut entered = false;
        for frame in 0..82 {
            let f = FrameInput {
                x: 300.,
                y: 200.,
                width: 800.,
                height: 500.,
                unit: 1.,
                time: 1. + frame as f64 * 0.04,
                dt: 0.04,
                demo: if frame == 2 { action } else { "" },
                ..Default::default()
            };
            pet.step(f);
            entered |= pet.state == action;
            if frame % 13 == 5 {
                let scale = if frame % 2 == 0 { 0.7 } else { 2.1 };
                let side = (216_f32 * scale).ceil() as usize;
                let mut buf = vec![0; side * side * 4];
                cat.draw(&pet, frame % 7, scale, f.time, side, &mut buf);
                assert!(
                    buf.chunks_exact(4).filter(|rgba| rgba[3] >= 250).count() > 500,
                    "{action} {frame} {scale}"
                );
            }
        }
        assert!(entered, "missing {action}");
    }
}

#[test]
fn gentle_strokes_trigger_purring() {
    let mut pet = Kitten::default();
    let mut f = FrameInput {
        x: 200.,
        y: 150.,
        unit: 1.,
        width: 500.,
        height: 300.,
        dt: 0.04,
        time: 1.,
        ..Default::default()
    };
    pet.step(f);
    for frame in 0..25 {
        f.time += f.dt;
        f.x = pet.x - 12. + frame as f64;
        f.y = pet.y - 24.;
        pet.step(f);
        if pet.state == "pet" {
            return;
        }
    }
    panic!("petting was not detected")
}

#[test]
fn relocation_preserves_sleep() {
    let mut pet = Kitten::default();
    let mut f = FrameInput {
        x: 140.,
        y: 80.,
        width: 220.,
        height: 100.,
        unit: 1.,
        dt: 0.04,
        fast_rest: true,
        ..Default::default()
    };
    for i in 0..155 {
        f.time = 1. + i as f64 * 0.04;
        pet.step(f);
    }
    assert_eq!(pet.state, "sleep");
    f.x = 650.;
    f.y = 400.;
    f.width = 1100.;
    f.height = 700.;
    f.time += 0.04;
    pet.relocate(f.x, f.y, f.time);
    pet.step(f);
    assert_eq!(pet.state, "sleep");
    assert!((pet.x - f.x).abs() < 90.);
}

#[test]
fn gpui_upload_tracks_visible_bounds() {
    let mut buf = [0; 4 * 5 * 4];
    buf[28..32].copy_from_slice(&[64, 32, 16, 128]);
    buf[52..56].copy_from_slice(&[255, 80, 0, 255]);
    assert_eq!(to_straight_bgra(&mut buf, 5), [2, 1, 4, 3]);
    assert_eq!(&buf[28..32], &[32, 64, 128, 128]);
    assert_eq!(&buf[52..56], &[0, 80, 255, 255]);
}
