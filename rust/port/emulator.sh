#!/usr/bin/env bash
# Firestore emulator for the port, same arguments as devenv.nix. EMULATOR_PORT
# runs a second one beside `just dev`.
jar=$(find /nix/store/*cloud-firestore-emulator-1.20.4/ -name cloud-firestore-emulator.jar | head -1)
exec nix shell nixpkgs#jdk21_headless -c java -Duser.language=en -cp "$jar" \
  com.google.cloud.datastore.emulator.firestore.CloudFirestore --host 127.0.0.1 --port "${EMULATOR_PORT:-8200}" --project_id demo-carrot
