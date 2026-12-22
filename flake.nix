{
  description = "se: systems engineering for agent-built software";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    # The stable se that runs this repo's own se/ process (self-hosting).
    # Move the tag when a milestone is accepted; never point it at HEAD.
    se-stable.url = "git+file:.?ref=refs/tags/v0.6";
  };

  outputs = { self, nixpkgs, flake-utils, se-stable }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
      in
      {
        packages.default = pkgs.rustPlatform.buildRustPackage {
          pname = "se";
          version = "0.1.0";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = [ pkgs.makeWrapper ];
          nativeCheckInputs = [ pkgs.git ] ++ pkgs.lib.optional pkgs.stdenv.isLinux pkgs.bubblewrap;
          # se runs gates under bubblewrap on Linux and refuses without it.
          postInstall = pkgs.lib.optionalString pkgs.stdenv.isLinux ''
            wrapProgram $out/bin/se --prefix PATH : ${pkgs.lib.makeBinPath [ pkgs.bubblewrap ]}
          '';
        };

        devShells.default = pkgs.mkShell {
          packages = with pkgs; [
            cargo
            rustc
            clippy
            rustfmt
            rust-analyzer
            cargo-nextest
            cargo-mutants
            bubblewrap
            poppler-utils
            se-stable.packages.${system}.default
            (lua5_4.withPackages (ps: [ ps.luaunit ]))
          ];
        };
      });
}
