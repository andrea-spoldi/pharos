# Branded builds

A platform team can ship Pharos as its own app: its name and icon, its own app id, and its
platform repo built in, so a developer's first launch is one click (**Connect**) instead of
typing a URL. Developers can still choose **Use a different repo…**.

## A branding folder

```
branding/acme/
  platform.json     {"url": "git@gitlab.acme:platform/pharos.git", "branch": "main"}
  icon.png          square source image, 1024×1024 recommended
  tauri.conf.json   {"productName": "Acme Pharos", "identifier": "com.acme.pharos",
                     "app": {"windows": [{"title": "Acme Pharos"}]}}
```

- `platform.json`: `url` is required; `branch` defaults to `main`. Unknown keys are rejected.
- `tauri.conf.json` is merged over `src-tauri/tauri.conf.json`. `productName`, `identifier` and the
  window `title` are required; `version` is the only other key allowed, so a brand can't loosen the
  CSP or run its own build commands. The identifier must not be `io.pharos.desktop`: it decides the
  app's data folder and keychain entries, so each brand keeps its own.

## Build

```sh
npm run build:branded -- branding/acme   # package (tauri build)
npm run dev:branded -- branding/acme     # run it in development
```

The script checks the folder, generates the icon set with `tauri icon`, and runs Tauri with the
overlay. `platform.json` is checked again by `src-tauri/build.rs` and compiled into the app; an
invalid file fails the build. The URL never comes from the UI: **Connect** asks the backend to
clone the repo it was built with.

`branding/example/` is the demo brand ("Example Platform", repo `/tmp/pharos-demo`).
