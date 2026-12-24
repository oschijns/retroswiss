# RetroSwiss

# Test animated sprite
build-anim:
    mkdir -p output/anim
    cargo run --package retroswiss-graphics --features "binary" -- --manifest assets/manifest-anim.toml

# Format text
build-text:
    cargo run --package retroswiss-dialog --features "binary" -- -l 20 -p 4 "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, \x0C quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat. Duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla pariatur. Excepteur sint occaecat cupidatat non proident, \x0C sunt in culpa qui officia deserunt mollit anim id est laborum."

# Generate a tileset for the given target system
build target:
    mkdir -p output/{{ target }}
    cargo run --package retroswiss-graphics --features "binary" -- --manifest assets/manifest-{{ target }}.toml
