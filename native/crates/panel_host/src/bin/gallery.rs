//! Headless render of an arbitrary UI tree (+ optional layout command) to a PNG, for checking widgets,
//! charts and docking without Minecraft. Usage: gallery <tree.json> <out.png> [command.json] [WxH]
use gpui::{px, size};
use panel_host::{headless::Headless, host::Host};

fn main() -> anyhow::Result<()> {
    panel_host::logger::init();
    let args: Vec<String> = std::env::args().collect();
    let tree = std::fs::read_to_string(&args[1])?;
    let out = &args[2];
    let cmd = args.get(3).filter(|s| !s.is_empty()).map(std::fs::read_to_string).transpose()?;
    let (w, h) = args.get(4).and_then(|s| s.split_once('x')).map_or((1280., 720.), |(a, b)| (a.parse().unwrap(), b.parse().unwrap()));
    let scale = 2f32;
    let gl = Headless::new((w * scale) as i32, (h * scale) as i32)?;
    let mut host = unsafe { Host::new(&mut |s| gl.loader.load(s), size(px(w), px(h)), scale)? };
    let frame = |host: &mut Host| {
        gl.clear_game();
        host.frame(w, h, scale);
    };
    // The host exists after the first frame; GALLERY_SAME_FRAME=1 then sends tree + commands without a
    // frame between them (what Kotlin does when a layout opens panels).
    frame(&mut host);
    host.set_tree_json(&tree)?;
    if std::env::var("GALLERY_SAME_FRAME").is_err() {
        frame(&mut host);
    }
    if let Some(cmd) = cmd {
        for line in cmd.lines().filter(|l| !l.trim().is_empty()) {
            if let Some(r) = host.command_json(line)? {
                println!("command -> {r}");
            }
            frame(&mut host);
        }
    }
    for _ in 0..3 {
        frame(&mut host);
    }
    gl.write_png(out)?;
    println!("{}", host.debug_json());
    for (x, y) in [(640., 400.), (100., 300.), (1200., 300.), (640., 650.)] {
        println!("wantsMouse({x},{y}) = {}", host.wants_mouse(x, y));
    }
    println!("gl error: {}", gl.gl_error());
    host.shutdown();
    Ok(())
}
