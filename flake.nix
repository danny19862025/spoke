{
  description = "Spoke, a radial launcher for the windows you have open";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";

  outputs = { self, nixpkgs }:
    let
      forEachSystem = nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ];
    in
    {
      packages = forEachSystem (system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          manifest = nixpkgs.lib.importTOML ./Cargo.toml;
          # Programs Spoke runs. Yours come first if you have them installed.
          helpers = with pkgs; [ curl grim slurp systemd wireplumber wl-clipboard ];
        in
        {
          default = pkgs.rustPlatform.buildRustPackage {
            pname = "spoke";
            version = manifest.workspace.package.version;
            src = self;
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [ "-p" "spoke-linux" ];
            cargoTestFlags = [ "-p" "spoke-linux" ];
            nativeBuildInputs = [ pkgs.makeWrapper ];
            postInstall = ''
              mv $out/bin/spoke-linux $out/bin/spoke
              wrapProgram $out/bin/spoke --suffix PATH : ${pkgs.lib.makeBinPath helpers}
              install -Dm644 assets/linux/spoke.desktop -t $out/share/applications
              install -Dm644 assets/linux/spoke.svg -t $out/share/icons/hicolor/scalable/apps
            '';
            meta = {
              description = "Radial launcher for the windows you have open";
              homepage = "https://github.com/danny19862025/spoke";
              license = pkgs.lib.licenses.mit;
              mainProgram = "spoke";
              platforms = pkgs.lib.platforms.linux;
            };
          };
        });
    };
}
