#!/bin/sh
# Installs the Veltrunox server as a systemd service on a Raspberry Pi (or any Debian system).
# Run as root from the folder that holds this script, veltrunox-server and veltrunox.toml, and
# on x64 the analysis program with its folders graphs/, openvino/ and onnxruntime/, and
# optionally cuda/.
# Existing configuration and data are kept, so running it again updates the binary only.
set -eu
[ "$(id -u)" -eq 0 ] || { echo "Run as root (sudo ./install.sh)." >&2; exit 1; }
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
[ -f "$here/veltrunox-server" ] || { echo "veltrunox-server not found next to install.sh." >&2; exit 1; }

user=veltrunox
data=/var/lib/veltrunox
config=/etc/veltrunox/veltrunox.toml

# The audio group gives the service access to the sound card.
id "$user" >/dev/null 2>&1 || useradd --system --home-dir "$data" --create-home --shell /usr/sbin/nologin "$user"
usermod -aG audio "$user"

if [ -f "$here/veltrunox-analyzer" ]; then
    # The server looks for the analysis program beside itself.
    home=/usr/local/lib/veltrunox
    install -d "$home"
    install -m 0755 "$here/veltrunox-server" "$here/veltrunox-analyzer" "$home/"
    rm -rf "$home/graphs" "$home/openvino" "$home/onnxruntime"
    cp -R "$here/graphs" "$here/openvino" "$here/onnxruntime" "$home/"
    # Optional, for NVIDIA cards (scripts/fetch-cuda.sh).
    rm -rf "$home/cuda"
    [ ! -d "$here/cuda" ] || cp -R "$here/cuda" "$home/"
    chmod -R a+rX "$home"
    ln -sf "$home/veltrunox-server" /usr/local/bin/veltrunox-server
else
    # A link of an earlier installation must not be written through.
    rm -f /usr/local/bin/veltrunox-server
    install -m 0755 "$here/veltrunox-server" /usr/local/bin/veltrunox-server
fi
install -d /etc/veltrunox
if [ ! -f "$config" ]; then
    install -m 0644 "$here/veltrunox.toml" "$config"
    # Absolute, so the command line finds the data from any directory.
    sed -i "s|^data_dir = .*|data_dir = \"$data/data\"|" "$config"
    echo "Wrote $config; set address and audio_device there."
fi

cat > /etc/systemd/system/veltrunox.service <<UNIT
[Unit]
Description=Veltrunox server
After=network-online.target sound.target
Wants=network-online.target

[Service]
User=$user
# Relative paths in the configuration (the database directory) are relative to this directory.
WorkingDirectory=$data
ExecStart=/usr/local/bin/veltrunox-server --config $config
Restart=on-failure

[Install]
WantedBy=multi-user.target
UNIT

systemctl daemon-reload
systemctl enable veltrunox.service
systemctl restart veltrunox.service
echo "Installed. Logs: journalctl -u veltrunox -f"
