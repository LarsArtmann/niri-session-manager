{ buildRustPackage, lib }:
buildRustPackage (
  _finalAttrs:
  let
    cargoToml = builtins.fromTOML (builtins.readFile ./Cargo.toml);
  in
  {
    pname = "niri-session-manager";
    src = lib.sources.cleanSourceWith {
      src = ./.;
      filter =
        path: type:
        type == "directory"
        || lib.hasSuffix "docs/example-session.json" path
        || lib.hasSuffix ".jsonl" (baseNameOf path)
        || lib.any (ext: lib.hasSuffix ext (baseNameOf path)) [
          ".rs"
          ".toml"
          ".lock"
          ".nix"
        ];
    };
    inherit (cargoToml.package) version;

    cargoLock = {
      lockFile = ./Cargo.lock;
    };

    meta = {
      description = "Saves and restores niri window layouts across compositor restarts and reboots";
      mainProgram = "niri-session-manager";
      license = lib.licenses.gpl3Only;
      # niri is a Linux compositor and terminal-state recovery walks /proc.
      platforms = lib.platforms.linux;
    };
  }
)
