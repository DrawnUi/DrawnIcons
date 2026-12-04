# DrawnIcons TODO

- Stale stroke fragments in tiles after a size change (Nick's report, 2026-12-04). drawnui-rust could not reproduce on the web build; waiting on whether Nick saw it on the Windows desktop exe or the web page.
- Chrome logs "GPU stall due to ReadPixels" on the web build (seen in headless Chromium, software GL). Find what reads pixels back each frame; perf is priority one.
- File > Open icons on Android / iOS: no picker yet (line dimmed there).
- Icon fonts: WOFF / WOFF2 not read (TTF / OTF only).
- Desktop save dialog for exports (today: Pictures\DrawnUI).
- Measure FPS while dragging the size slider (every visible tile records again per step).
- Site: icons.drawnui.net (Cloudflare Pages), og.png, robots.txt, sitemap.xml, llms.txt.
