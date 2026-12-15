//! X11 accepts ARGB words on the window. Wayland associates icons by app ID.

use x11rb::{connection::Connection, protocol::xproto::*, wrapper::ConnectionExt as _};

// GPUI 0.2.2 does not implement HasWindowHandle on X11. Match only our PID.
pub fn set() -> anyhow::Result<()> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return Ok(());
    }
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let pid = conn.intern_atom(false, b"_NET_WM_PID")?.reply()?.atom;
    let clients = conn.intern_atom(false, b"_NET_CLIENT_LIST")?.reply()?.atom;
    let list = conn
        .get_property(false, root, clients, AtomEnum::WINDOW, 0, 4096)?
        .reply()?;
    let mut ids = conn.query_tree(root)?.reply()?.children;
    ids.extend(list.value32().into_iter().flatten());
    let mut queries = vec![];
    for id in ids {
        queries.push((
            id,
            conn.get_property(false, id, pid, AtomEnum::CARDINAL, 0, 1)?,
        ));
    }
    let Some(id) = queries.into_iter().find_map(|(id, q)| {
        (q.reply().ok()?.value32()?.next()? == std::process::id()).then_some(id)
    }) else {
        return Ok(());
    };
    let atom = conn.intern_atom(false, b"_NET_WM_ICON")?.reply()?.atom;
    let image = image::load_from_memory(include_bytes!("../assets/pocket.png"))?.to_rgba8();
    let mut words = vec![image.width(), image.height()];
    words.extend(image.pixels().map(|p| {
        let [r, g, b, a] = p.0;
        u32::from_be_bytes([a, r, g, b])
    }));
    conn.change_property32(PropMode::REPLACE, id, atom, AtomEnum::CARDINAL, &words)?
        .check()?;
    Ok(())
}
