{
  description = "Dev shell for the pictionary backend (Rust) and frontend (Node)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
      in
      {
        devShells.default = pkgs.mkShell {
          packages = with pkgs; [
            # backend
            cargo
            rustc
            clippy
            rustfmt
            rust-analyzer
            # frontend
            nodejs
          ];

          # rust-analyzer needs the std sources to resolve std types
          RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";
        };
      });
}
