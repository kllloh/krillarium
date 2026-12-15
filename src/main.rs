mod audio;
mod canvas;
mod save;
mod scene;
mod sim;
mod ui;

use canvas::Canvas;
use macroquad::prelude as mq;
use ui::{App, Pointer};

/// The smallest picture that fits everything. Larger windows show it at 2x,
/// 3x, 4x... and any space left over becomes more picture, not black bars.
const MIN_W: f32 = 640.0;
const MIN_H: f32 = 360.0;

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::args().any(|a| a == "--shot") {
        return shot();
    }
    let conf = mq::Conf {
        window_title: "Krillarium".into(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        ..Default::default()
    };
    macroquad::Window::from_config(conf, run());
}

async fn run() {
    let mut app = save::load()
        .and_then(|text| App::from_text(&text))
        .unwrap_or_else(|| App::new((macroquad::miniquad::date::now() * 1000.0) as u64));
    let mut since_save = 0.0;
    let mut cv = Canvas::new(1, 1);
    let mut rgba = vec![];
    let mut tex: Option<mq::Texture2D> = None;
    let mut full = false;
    let mut pinch: Option<f32> = None;
    // Sounds are made in the background; the tank is silent until they arrive.
    let audio = std::sync::Arc::new(std::sync::Mutex::new(None));
    let arriving = audio.clone();
    macroquad::experimental::coroutines::start_coroutine(async move {
        let loaded = audio::Audio::load().await;
        *arriving.lock().unwrap() = loaded;
    });
    loop {
        let dpi = mq::screen_dpi_scale();
        let (pw, ph) = (mq::screen_width() * dpi, mq::screen_height() * dpi);
        let fit = (pw / MIN_W).min(ph / MIN_H);
        // Whole-number scaling keeps every pixel square; tiny windows shrink to fit.
        let scale = if fit >= 1.0 { fit.floor() } else { fit.max(0.1) };
        let (w, h) = ((pw / scale).ceil() as i32, (ph / scale).ceil() as i32);
        if (cv.w, cv.h) != (w, h) {
            cv = Canvas::new(w, h);
            tex = None;
        }

        let (mx, my) = mq::mouse_position();
        let ptr = Pointer {
            x: (mx * dpi / scale) as i32,
            y: (my * dpi / scale) as i32,
            down: mq::is_mouse_button_down(mq::MouseButton::Left),
            pressed: mq::is_mouse_button_pressed(mq::MouseButton::Left),
            wheel: mq::mouse_wheel().1,
        };
        // Two fingers: spread to zoom in, pinch to zoom out.
        match mq::touches()[..] {
            [ref a, ref b, ..] => {
                app.forget_press();
                let apart = a.position.distance(b.position).max(1.0);
                let start = *pinch.get_or_insert(apart);
                if !(0.75..1.33).contains(&(apart / start)) {
                    let mid = (a.position + b.position) * 0.5 * dpi / scale;
                    let off = (mid.x - (w - ui::PANEL_W) as f32 / 2.0, mid.y - h as f32 / 2.0);
                    app.zoom_by(if apart > start { 1 } else { -1 }, off);
                    pinch = Some(apart);
                }
            }
            _ => pinch = None,
        }
        for (keys, step) in [([mq::KeyCode::Equal, mq::KeyCode::KpAdd], 1), ([mq::KeyCode::Minus, mq::KeyCode::KpSubtract], -1)] {
            if keys.into_iter().any(mq::is_key_pressed) {
                app.zoom_by(step, (0.0, 0.0));
            }
        }
        if mq::is_key_pressed(mq::KeyCode::Key0) {
            app.zoom_out_fully();
        }
        if mq::is_key_pressed(mq::KeyCode::M) {
            app.toggle_sound();
        }
        for (key, dx, dy) in [(mq::KeyCode::Left, -1.0, 0.0), (mq::KeyCode::Right, 1.0, 0.0), (mq::KeyCode::Up, 0.0, -1.0), (mq::KeyCode::Down, 0.0, 1.0)] {
            if mq::is_key_down(key) {
                let d = 260.0 * mq::get_frame_time().min(0.1);
                app.pan(dx * d, dy * d);
            }
        }
        if mq::is_key_pressed(mq::KeyCode::Space) {
            app.toggle_pause();
        }
        for (key, s) in [(mq::KeyCode::Key1, 1.0), (mq::KeyCode::Key2, 2.0), (mq::KeyCode::Key3, 8.0)] {
            if mq::is_key_pressed(key) {
                app.set_speed(s);
            }
        }
        if mq::is_key_pressed(mq::KeyCode::F) || mq::is_key_pressed(mq::KeyCode::F11) {
            full = !full;
            mq::set_fullscreen(full);
        }

        app.update(mq::get_frame_time().min(0.1));
        app.draw(&mut cv, ptr);
        if let Some(a) = audio.lock().unwrap().as_mut() {
            a.update(app.mix(), mq::get_frame_time().min(0.1));
            for cue in app.cues.drain(..) {
                if app.sound {
                    a.play(cue);
                }
            }
        }
        app.cues.clear();
        since_save += mq::get_frame_time();
        if app.changed || (since_save > 3.0 && app.speed > 0.0) {
            save::store(&app.to_text());
            app.changed = false;
            since_save = 0.0;
        }
        cv.rgba(&mut rgba);
        let t = tex.get_or_insert_with(|| {
            let t = mq::Texture2D::from_rgba8(w as u16, h as u16, &rgba);
            t.set_filter(mq::FilterMode::Nearest);
            t
        });
        t.update_from_bytes(w as u32, h as u32, &rgba);
        mq::clear_background(mq::BLACK);
        let size = mq::vec2(w as f32, h as f32) * scale / dpi;
        mq::draw_texture_ex(t, 0.0, 0.0, mq::WHITE, mq::DrawTextureParams { dest_size: Some(size), ..Default::default() });
        mq::next_frame().await;
    }
}

/// Render without a window, for checking the look:
/// `krillarium --shot out.png --days 5 --size 1920x1080 --set light=1,pump=0`
#[cfg(not(target_arch = "wasm32"))]
fn shot() {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let path = get("--shot").expect("--shot needs a file name");
    let days: f32 = get("--days").map_or(0.2, |d| d.parse().unwrap());
    let size = get("--size").unwrap_or("1920x1080".into());
    let (pw, ph) = size.split_once('x').map(|(a, b)| (a.parse::<i32>().unwrap(), b.parse::<i32>().unwrap())).unwrap();
    let k = ((pw as f32 / MIN_W).min(ph as f32 / MIN_H).floor() as i32).max(1);

    let mut app = App::new(get("--seed").map_or(1, |s| s.parse().unwrap()));
    for pair in get("--set").unwrap_or_default().split(',').filter_map(|p| p.split_once('=')) {
        let v: f64 = pair.1.parse().unwrap();
        let c = &mut app.sim.ctl;
        match pair.0 {
            "light" => c.light = v,
            "day" => c.day_len = v,
            "heat" => c.heat = v,
            "pump" => c.pump = v,
            "mist" => c.mist = v,
            "minerals" => c.minerals = v,
            other => panic!("unknown control {other}"),
        }
    }
    app.sim.advance((days as f64 - 0.2).max(0.0));
    for _ in 0..360 {
        app.update(1.0 / 60.0);
    }
    for _ in 1..get("--zoom").map_or(1, |z| z.parse().unwrap()) {
        app.zoom_by(1, get("--at").and_then(|a| a.split_once(',').map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap()))).unwrap_or((0.0, 0.0)));
        (0..60).for_each(|_| app.update(1.0 / 60.0));
    }
    let mut cv = Canvas::new((pw + k - 1) / k, (ph + k - 1) / k);
    app.draw(&mut cv, Pointer { x: -1, y: -1, ..Default::default() });
    // export_png writes bottom row first, so hand it over upside down.
    let mut img = mq::Image::gen_image_color(pw as u16, ph as u16, mq::BLACK);
    for y in 0..ph {
        for x in 0..pw {
            let [r, g, b] = canvas::PALETTE[cv.px[(y / k * cv.w + x / k) as usize] as usize];
            let i = (((ph - 1 - y) * pw + x) * 4) as usize;
            img.bytes[i..i + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
    img.export_png(&path);
    println!("{path}: day {:.1}, {} krill, {:?}", app.sim.day, app.sim.krill.len(), app.sim.mood());
}
