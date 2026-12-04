# DrawnIcons TODO

- Switch Cargo.toml back from the [patch.crates-io] git pin (DrawnUi.Rust 173ccfa) to drawnui 1.6.2 once it is on crates.io.
- Chrome logs "GPU stall due to ReadPixels" on the web build (seen in headless Chromium, software GL). Find what reads pixels back each frame; perf is priority one.
- File > Open icons on Android / iOS: no picker yet (line dimmed there).
- Icon fonts: WOFF / WOFF2 not read (TTF / OTF only).
- Desktop save dialog for exports (today: Pictures\DrawnUI).
- Measure FPS while dragging the size slider (every visible tile records again per step).
- Site: icons.drawnui.net (Cloudflare Pages), og.png, robots.txt, sitemap.xml, llms.txt.
