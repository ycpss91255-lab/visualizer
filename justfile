# Interim runner until ros_node-rs#1 template lands: local dev image (docker/dev.Dockerfile), workspace bind-mounted.
image := "visualizer-dev:interim"
docker_run := "docker run --rm -u " + `id -u` + ":" + `id -g` + " -v " + justfile_directory() + ":/ws -w /ws -e CARGO_HOME=/ws/.cargo-home -e CARGO_TARGET_DIR=/ws/target " + image

# Build the interim dev image (rust:1-bookworm + rustfmt/clippy; cached by Docker).
build-image:
    docker build -q -t {{image}} -f {{justfile_directory()}}/docker/dev.Dockerfile {{justfile_directory()}}/docker

# Run all core unit tests inside Docker (no ROS needed).
test *args: build-image
    {{docker_run}} cargo test --workspace {{args}}

# Format check + clippy (warnings are errors) inside Docker.
lint: build-image
    {{docker_run}} sh -c "cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings"

# Demo server settings [暫定]; override on the command line, e.g. `just web_port=8080 serve`.
web_port := "9090"
grpc_port := "9876"
memory_limit := "25%"
# Sequence timeline on which all outputs of one request share one time point.
timeline := "request"
# Optional .rrd recording: a path INSIDE the container (workspace is mounted at /ws), e.g.
# `RECORD_PATH=/ws/recordings/demo.rrd just serve`; its directory must exist. Empty = no recording.
record_path := env("RECORD_PATH", "")
# What the demo shows: 1 = on, 0 = off; e.g. `just show_planes=0 serve`.
show_image := "1"
show_masks := "1"
show_boxes := "1"
show_mask_comparisons := "1"
show_point_clouds := "1"
show_centers := "1"
show_planes := "1"
show_poses := "1"
show_pose_comparisons := "1"

# Host/IP the browser uses: $PUBLIC_HOST, else the host's first IP (`hostname -I`, evaluated only here,
# so `just test` / `just lint` work on hosts without it).
# Run the Rerun web viewer demo in Docker (synthetic data, 1 Hz). Open the printed viewer_url; Ctrl+C to stop.
serve: build-image
    docker run -it --rm --init --name visualizer-serve -u `id -u`:`id -g` -v {{justfile_directory()}}:/ws -w /ws -e CARGO_HOME=/ws/.cargo-home -e CARGO_TARGET_DIR=/ws/target -p {{web_port}}:{{web_port}} -p {{grpc_port}}:{{grpc_port}} -e VIZ_BIND_IP=0.0.0.0 -e VIZ_PUBLIC_HOST="${PUBLIC_HOST:-$(hostname -I | awk '{print $1}')}" -e VIZ_WEB_PORT={{web_port}} -e VIZ_GRPC_PORT={{grpc_port}} -e VIZ_MEMORY_LIMIT={{memory_limit}} -e VIZ_TIMELINE={{timeline}} -e VIZ_RECORD_PATH={{record_path}} -e VIZ_SHOW_IMAGE={{show_image}} -e VIZ_SHOW_MASKS={{show_masks}} -e VIZ_SHOW_BOXES={{show_boxes}} -e VIZ_SHOW_MASK_COMPARISONS={{show_mask_comparisons}} -e VIZ_SHOW_POINT_CLOUDS={{show_point_clouds}} -e VIZ_SHOW_CENTERS={{show_centers}} -e VIZ_SHOW_PLANES={{show_planes}} -e VIZ_SHOW_POSES={{show_poses}} -e VIZ_SHOW_POSE_COMPARISONS={{show_pose_comparisons}} {{image}} cargo run --example demo
