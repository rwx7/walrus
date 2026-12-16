# walrus dependency graph

```mermaid
graph LR
  classDef rust fill:#a5b3bf,color:#0d1117,stroke:#a5b3bf
  classDef typescript fill:#c9d1d9,color:#0d1117,stroke:#c9d1d9
  artifacts["artifacts<br/>Artifacts"]:::rust
  root["root<br/>Root package"]:::rust
  scripts["scripts<br/>Scripts"]:::rust
  src["src<br/>Src"]:::rust
  src_assets["src/assets<br/>Static assets"]:::rust
  src_color["src/color<br/>Color"]:::rust
  src_commands["src/commands<br/>Commands"]:::rust
  src_commands_helpers["src/commands/helpers<br/>Helpers"]:::rust
  src_core["src/core<br/>Core"]:::rust
  src_render["src/render<br/>Render"]:::rust
  third_party_mcu_material_color["third_party/mcu-material-color<br/>Mcu-material-color"]:::rust
  third_party_mcu_material_color_benches["third_party/mcu-material-color/benches<br/>Benches"]:::rust
  third_party_mcu_material_color_src["third_party/mcu-material-color/src<br/>Src"]:::rust
  src --> src_assets
  src --> src_color
  src --> src_commands
  src --> src_core
  src --> src_render
  src_color --> third_party_mcu_material_color_src
  src_commands --> src
  src_commands --> src_assets
  src_commands --> src_color
  src_commands --> src_commands_helpers
  src_commands --> src_core
  src_commands --> src_render
  src_commands --> third_party_mcu_material_color_src
  src_commands_helpers --> src_color
  src_render --> src_color
  src_render --> src_commands
  src_render --> src_core
  src_render --> third_party_mcu_material_color_src
  third_party_mcu_material_color_benches --> third_party_mcu_material_color_src
```
