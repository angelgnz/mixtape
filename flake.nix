{
  description = "mixtape - Music library synchronizer for Micro SD / DAP players with M3U/M3U8 playlist generation";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      supportedSystems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = nixpkgs.lib.genAttrs supportedSystems;
      cargoToml = builtins.fromTOML (builtins.readFile ./Cargo.toml);
      version = cargoToml.workspace.package.version;

      mkMixtapePackage =
        pkgs:
        let
          runtimeLibs = [
            pkgs.libxkbcommon
            pkgs.wayland
            pkgs.xorg.libX11
            pkgs.xorg.libXcursor
            pkgs.xorg.libXi
            pkgs.xorg.libXrandr
            pkgs.xorg.libxcb
            pkgs.libGL
          ];
          runtimeBins = [
            pkgs.rsync
            pkgs.util-linux
          ];
        in
        pkgs.rustPlatform.buildRustPackage {
          pname = "mixtape";
          inherit version;

          src = pkgs.lib.cleanSource ./.;

          cargoLock = {
            lockFile = ./Cargo.lock;
          };

          nativeBuildInputs = [
            pkgs.pkg-config
            pkgs.makeWrapper
          ];

          nativeCheckInputs = [
            pkgs.rsync
          ];

          buildInputs = runtimeLibs;

          postInstall = ''
            install -Dm644 contrib/mixtape-gui.desktop \
              "$out/share/applications/mixtape-gui.desktop"
            substituteInPlace "$out/share/applications/mixtape-gui.desktop" \
              --replace-fail "/usr/bin/mixtape-gui" "mixtape-gui"

            install -Dm644 contrib/mixtape.svg \
              "$out/share/icons/hicolor/scalable/apps/mixtape.svg"

            wrapProgram "$out/bin/mixtape" \
              --prefix PATH : "${pkgs.lib.makeBinPath runtimeBins}"

            wrapProgram "$out/bin/mixtape-gui" \
              --prefix PATH : "${pkgs.lib.makeBinPath runtimeBins}" \
              --prefix LD_LIBRARY_PATH : "${pkgs.lib.makeLibraryPath runtimeLibs}"
          '';

          meta = with pkgs.lib; {
            description = "Music library synchronizer for Micro SD / DAP players with M3U/M3U8 playlists (CLI, TUI, and GUI)";
            homepage = "https://github.com/angelgnz/mixtape";
            license = licenses.mit;
            platforms = platforms.linux;
            mainProgram = "mixtape-gui";
          };
        };
    in
    {
      packages = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          mixtapePkg = mkMixtapePackage pkgs;
        in
        {
          default = mixtapePkg;
          mixtape = mixtapePkg;
        }
      );

      apps = forAllSystems (
        system:
        let
          pkg = self.packages.${system}.default;
        in
        {
          default = {
            type = "app";
            program = "${pkg}/bin/mixtape-gui";
          };
          mixtape-gui = {
            type = "app";
            program = "${pkg}/bin/mixtape-gui";
          };
          mixtape = {
            type = "app";
            program = "${pkg}/bin/mixtape";
          };
        }
      );
    };
}
