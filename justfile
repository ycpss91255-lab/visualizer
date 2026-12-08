# Interim runner until ros_node-rs#1 template lands: plain Rust image, workspace bind-mounted.
image := "rust:1-bookworm"
docker_run := "docker run --rm -u " + `id -u` + ":" + `id -g` + " -v " + justfile_directory() + ":/ws -w /ws -e CARGO_HOME=/ws/.cargo-home -e CARGO_TARGET_DIR=/ws/target " + image

# Run all core unit tests inside Docker (no ROS needed).
test *args:
    {{docker_run}} cargo test --workspace {{args}}

# lint (rustfmt + clippy) comes with the ros_node-rs template; rust:1-bookworm lacks both components.

# Demo server settings [暫定]; override on the command line, e.g. `just web_port=8080 serve`.
web_port := "9090"
grpc_port := "9876"
memory_limit := "25%"
# Host/IP the browser uses; defaults to the host's first IP (`hostname -I`).
public_host := env("PUBLIC_HOST", `hostname -I | awk '{print $1}'`)

# Run the Rerun web viewer demo in Docker (synthetic data, 1 Hz). Open the printed viewer_url; Ctrl+C to stop.
serve:
    docker run -it --rm --init --name visualizer-serve -u `id -u`:`id -g` -v {{justfile_directory()}}:/ws -w /ws -e CARGO_HOME=/ws/.cargo-home -e CARGO_TARGET_DIR=/ws/target -p {{web_port}}:{{web_port}} -p {{grpc_port}}:{{grpc_port}} -e VIZ_BIND_IP=0.0.0.0 -e VIZ_PUBLIC_HOST={{public_host}} -e VIZ_WEB_PORT={{web_port}} -e VIZ_GRPC_PORT={{grpc_port}} -e VIZ_MEMORY_LIMIT={{memory_limit}} {{image}} cargo run --example demo
