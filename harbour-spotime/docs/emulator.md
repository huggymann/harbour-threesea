# The Sailfish OS emulator

The 5.1.0.11 VirtualBox emulator runs the i486 build (the SDK's own target). Its Sailfish Secrets
daemon is absent, so the Full flavour's offline store and token storage are unavailable there;
the Lite flavour is the one to exercise on the emulator.

## Start and deploy

```sh
scripts/emulator-start.sh              # headless, portrait-native 768x1280
FLAVOUR=lite scripts/sdk-build.sh i486
FLAVOUR=lite scripts/emulator-deploy.sh
```

`scripts/emulator-deploy.sh` copies the newest i486 RPM into the VM and installs it, stopping any
running instance first. Then:

```sh
ssh -p 2223 -i ~/SailfishOS/emulator/share/id_ed25519 defaultuser@127.0.0.1
invoker --type=silica-qt5 /usr/bin/harbour-spotime
```

## Driving it

`scripts/emulator.py` (needs VirtualBox's `vboxapi`) takes screenshots and taps:

```sh
scripts/emulator.py shot /tmp/spotime.png
scripts/emulator.py tap 384 640
scripts/emulator.py swipe 384 900 384 300
```

Phase 0's check: the start-up page shows "Core 0.1.0, running" once the core has opened its data
directory. `scripts/emulator-close-app.py` stops the app.
