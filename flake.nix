{
  description = "Development environment for rust-proxy.github.io documentation sites and Config Studio";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          f (
            import nixpkgs {
              inherit system;
            }
          )
        );
    in
    {
      devShells = forAllSystems (
        pkgs:
        let
          isLinux = pkgs.stdenv.hostPlatform.isLinux;
          pythonEnv = pkgs.python313;
          runtimeLibs = pkgs.lib.optionals isLinux [
            pkgs.stdenv.cc.cc.lib
            pkgs.zlib
          ];
          basePackages =
            with pkgs;
            [
              just
              nodejs_24
              pkg-config
              pythonEnv
              rustup
              uv
              wasm-pack
            ]
            ++ pkgs.lib.optionals isLinux [
              pkgs.openssl
            ];
          baseEnv = {
            UV_PYTHON = "${pythonEnv}/bin/python3";
            UV_PYTHON_PREFERENCE = "only-system";
            UV_PYTHON_DOWNLOADS = "never";
          }
          // pkgs.lib.optionalAttrs isLinux {
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;
          };
        in
        {
          default = pkgs.mkShell {
            packages = basePackages;
            env = baseEnv;
          };

          browser = pkgs.mkShell {
            packages = basePackages ++ [
              pkgs.playwright-driver.browsers
            ];
            env = baseEnv // {
              PLAYWRIGHT_BROWSERS_PATH = "${pkgs.playwright-driver.browsers}";
              PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD = "1";
              PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS = "true";
            };
          };
        }
      );

      formatter = forAllSystems (pkgs: pkgs.nixfmt-tree);
    };
}
