{
  description = "helm-forge — Helm chart generator backend for iac-forge";

  inputs.substrate.url = "github:pleme-io/substrate";

  outputs = { substrate, ... }: substrate.rust.library {
    src = ./.;
    tests.cargo.runs = [ { args = [ "--workspace" "--all-features" ]; } ];
  };
}
