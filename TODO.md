# DrawnIcons TODO

- Chrome logs "GPU stall due to ReadPixels" on the web build (seen in headless Chromium, software GL). Find what reads pixels back each frame; perf is priority one.
- File > Open icons on Android / iOS: no picker yet (line dimmed there).
- Icon fonts: WOFF / WOFF2 not read (TTF / OTF only).
- Desktop save dialog for exports (today: Pictures\DrawnUI).
- Measure FPS while dragging the size slider (every visible tile records again per step).
- Search Console: submit https://icons.drawnui.net/sitemap.xml (site live 2026-12-04, Pages project icons-drawnui; publish = dev/build-web.ps1, then `npx wrangler@4 pages deploy dist --project-name icons-drawnui --branch master` from the repo root so functions/ goes along).
