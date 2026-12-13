{ pkgs }:
pkgs.mkShell {
  packages = builtins.attrValues {
    inherit (pkgs) # nix formatters
      nixfmt
      statix
      # docs
      lychee
      codespell
      markdownlint-cli
      # rust
      rustc
      cargo
      clippy
      rust-analyzer
      rustfmt
      cargo-deny
      cargo-audit
      cargo-machete
      # buildflow linters for the one Python script (scripts/md-table-realign.py)
      bandit
      mypy
      ruff
      # nix vulnerability scanner (reads vulnix-whitelist.toml through buildflow)
      vulnix
      ;
    inherit (pkgs.python3Packages) # more buildflow linters for that script
      pyupgrade
      vulture
      ;
  };
  RUST_SRC_PATH = "${pkgs.rust.packages.stable.rustPlatform.rustLibSrc}";
}
