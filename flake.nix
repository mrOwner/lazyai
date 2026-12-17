{
  description = "lazyai: a lazygit-style terminal UI for AI coding sessions";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs =
    { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;
      systems = [
        "aarch64-darwin"
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = f: lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      cargoToml = lib.importTOML ./Cargo.toml;

      lazyai =
        {
          lib,
          rustPlatform,
          installShellFiles,
          stdenv,
        }:
        rustPlatform.buildRustPackage {
          pname = "lazyai";
          inherit (cargoToml.workspace.package) version;
          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./README.md
              ./crates
            ];
          };
          cargoLock.lockFile = ./Cargo.lock;
          cargoBuildFlags = [ "--package" "lazyai" ];
          cargoTestFlags = [ "--workspace" ];
          nativeBuildInputs = [ installShellFiles ];
          postInstall = lib.optionalString (stdenv.buildPlatform.canExecute stdenv.hostPlatform) ''
            $out/bin/lazyai man > lazyai.1
            installManPage lazyai.1
            installShellCompletion --cmd lazyai \
              --bash <($out/bin/lazyai completions bash) \
              --zsh <($out/bin/lazyai completions zsh) \
              --fish <($out/bin/lazyai completions fish)
          '';
          meta = {
            description = "Terminal UI for managing AI coding sessions (Claude Code) per project";
            homepage = "https://github.com/mrOwner/lazyai";
            license = lib.licenses.mit;
            mainProgram = "lazyai";
            platforms = systems;
          };
        };
    in
    {
      overlays.default = final: _prev: { lazyai = final.callPackage lazyai { }; };

      packages = forAllSystems (pkgs: {
        default = pkgs.callPackage lazyai { };
      });

      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          inputsFrom = [ self.packages.${pkgs.stdenv.hostPlatform.system}.default ];
          packages = with pkgs; [
            rustc
            cargo
            clippy
            rustfmt
            rust-analyzer
            cargo-dist
            release-plz
          ];
        };
      });

      formatter = forAllSystems (pkgs: pkgs.nixfmt);

      homeManagerModules.default =
        {
          config,
          lib,
          pkgs,
          ...
        }:
        let
          cfg = config.programs.lazyai;
          tomlFormat = pkgs.formats.toml { };
        in
        {
          options.programs.lazyai = {
            enable = lib.mkEnableOption "lazyai, a terminal UI for AI coding sessions";
            package = lib.mkOption {
              type = lib.types.package;
              default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
              defaultText = lib.literalExpression "lazyai.packages.\${system}.default";
              description = "The lazyai package to install.";
            };
            settings = lib.mkOption {
              inherit (tomlFormat) type;
              default = { };
              example = lib.literalExpression ''
                {
                  sessions.remote_control_on_create = true;
                  editor.default = "nvim";
                  keys.projects.attention_filter = "f";
                }
              '';
              description = "Contents of {file}`~/.config/lazyai/config.toml`.";
            };
          };

          config = lib.mkIf cfg.enable {
            home.packages = [ cfg.package ];
            xdg.configFile."lazyai/config.toml" = lib.mkIf (cfg.settings != { }) {
              source = tomlFormat.generate "lazyai-config.toml" cfg.settings;
            };
          };
        };
    };
}
