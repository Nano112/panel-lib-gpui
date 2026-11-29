//! Headless end-to-end test of the overlay host: render, hit-test pass-through, drag, close, menu, typing.
use gpui::{px, size};
use panel_host::{headless::Headless, host::Host};

const TREE: &str = r##"{
  "accent": "#5b8def",
  "status": "J: toggle overlay · Esc: back",
  "menus": [{"id":"demo","title":"Demo","items":[
     {"id":"demo:toggle:demo:main","label":"Demo panel","checked":true},
     {"separator":true},
     {"id":"demo:about","label":"About","enabled":true},
     {"id":"demo:disabled","label":"Disabled item","enabled":false}]}],
  "panels": [{"id":"demo:main","title":"Demo panel","w":320,"h":420,"body":[
     {"t":"heading","s":"Hello from GPUI"},
     {"t":"text","s":"Rendered by gpui inside Minecraft's GL context.","dim":true},
     {"t":"row","children":[{"t":"button","id":"inc","label":"Increment","variant":"primary"},{"t":"button","id":"reset","label":"Reset"}]},
     {"t":"checkbox","id":"flag","label":"Enable feature","checked":true},
     {"t":"input","id":"name","value":"","placeholder":"Type here…"},
     {"t":"progress","value":0.42},
     {"t":"row","children":[{"t":"tag","s":"gpui"},{"t":"tag","s":"ok","kind":"success"},{"t":"tag","s":"warn","kind":"warning"}]},
     {"t":"separator"},
     {"t":"key_value","k":"Counter","v":"0"}]}]
}"##;

fn main() -> anyhow::Result<()> {
    panel_host::logger::init();
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let (w, h, scale) = (1280f32, 720f32, 2f32);
    let gl = Headless::new((w * scale) as i32, (h * scale) as i32)?;
    let mut host = unsafe { Host::new(&mut |s| gl.loader.load(s), size(px(w), px(h)), scale)? };
    host.set_tree_json(TREE)?;
    let frame = |host: &mut Host| {
        gl.clear_game();
        host.frame(w, h, scale);
        host.frame(w, h, scale);
    };
    frame(&mut host);
    gl.write_png(&format!("{out}/overlay_1_initial.png"))?;
    println!("dbg1 {}", host.debug_json());
    for h in host.debug_hitboxes() { println!("  hitbox {h}"); }

    let mut fails = 0;
    let mut check = |name: &str, ok: bool| {
        println!("{} {name}", if ok { "PASS" } else { "FAIL" });
        if !ok {
            fails += 1;
        }
    };
    check("game area passes through", !host.wants_mouse(800., 600.));
    check("panel title captures", host.wants_mouse(120., 70.));
    check("toolbar captures", host.wants_mouse(600., 10.));

    // Drag the panel by its title bar.
    host.mouse_move(150., 70.);
    host.mouse_button(0, true, 0);
    frame(&mut host);
    host.mouse_move(450., 270.);
    frame(&mut host);
    host.mouse_button(0, false, 0);
    frame(&mut host);
    let dbg = host.debug_json();
    println!("dbg2 {dbg}");
    check("drag moved panel to (348,254)", dbg.contains("\"demo:main\":[348.0,254.0]"));
    check("old panel spot now passes through", !host.wants_mouse(120., 70.));
    gl.write_png(&format!("{out}/overlay_2_dragged.png"))?;

    // Close button: right edge of the title bar.
    host.mouse_move(348. + 320. - 20., 254. + 15.);
    frame(&mut host);
    host.mouse_button(0, true, 0);
    host.mouse_button(0, false, 0);
    frame(&mut host);
    let ev = host.drain_events_json().unwrap_or_default();
    println!("events after close click: {ev}");
    check("close event", ev.contains("\"kind\":\"close\",\"id\":\"demo:main\""));

    // Open the Demo menu.
    host.mouse_move(95., 15.);
    frame(&mut host);
    host.mouse_button(0, true, 0);
    host.mouse_button(0, false, 0);
    frame(&mut host);
    let dbg = host.debug_json();
    check("menu opened", dbg.contains("\"openMenu\":\"demo\""));
    gl.write_png(&format!("{out}/overlay_3_menu.png"))?;
    host.drain_events_json();

    // Widgets inside the dragged panel (panel origin 348,254; offsets from the hitbox dump).
    let click = |host: &mut Host, x: f32, y: f32| {
        host.mouse_move(x, y);
        frame(host);
        host.mouse_button(0, true, 0);
        host.mouse_button(0, false, 0);
        frame(host);
    };
    click(&mut host, 397., 366.);
    let ev = host.drain_events_json().unwrap_or_default();
    println!("button events: {ev}");
    check("button click event", ev.contains("\"kind\":\"click\",\"id\":\"demo:main/inc\""));
    click(&mut host, 364., 390.);
    let ev = host.drain_events_json().unwrap_or_default();
    println!("checkbox events: {ev}");
    check("checkbox toggle event (false)", ev.contains("\"kind\":\"toggle\",\"id\":\"demo:main/flag\",\"value\":false"));
    check("keyboard not wanted before focusing input", !host.wants_keyboard());
    click(&mut host, 459., 415.);
    check("keyboard wanted after focusing input", host.wants_keyboard());
    for ch in ["h", "e", "l", "l", "o"] {
        host.text(ch);
    }
    frame(&mut host);
    host.key(259, 1, 0); // backspace
    host.key(259, 0, 0);
    frame(&mut host);
    let ev = host.drain_events_json().unwrap_or_default();
    println!("input events: {ev}");
    check("typed 'hello' then backspace -> 'hell'", ev.contains("\"value\":\"hell\"") && ev.contains("\"value\":\"hello\""));
    host.key(65, 1, 8); // cmd-a
    host.key(65, 0, 8);
    host.text("GPUI");
    frame(&mut host);
    let ev = host.drain_events_json().unwrap_or_default();
    println!("select-all events: {ev}");
    check("cmd-a + type replaces text", ev.contains("\"value\":\"GPUI\""));
    gl.write_png(&format!("{out}/overlay_4_typed.png"))?;
    host.blur();
    frame(&mut host);
    check("blur releases keyboard", !host.wants_keyboard());
    println!("dbg3 {dbg}");
    println!("glError 0x{:x}", gl.gl_error());
    println!("RESULT {}", if fails == 0 { "ALL PASS" } else { "FAILURES" });
    host.shutdown();
    Ok(())
}
