#!/bin/sh
# Runs the food diary on a Debian server with nginx. <host> is anything `ssh` accepts, with sudo.
#   deploy/server.sh configure <host> <domain>   set up the server; safe to run again
#   deploy/server.sh update    <host>            build the current code and put it online
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)

# Builds here, so that a small server doesn't have to, for the processor type `uname -m` reports there.
# Compiling the C parts for Linux needs a cross compiler, which is kept inside the build folder.
build() {
    target="$1-unknown-linux-musl"
    tools="$root/target/tools"
    if [ ! -x "$tools/bin/cargo-zigbuild" ]; then
        python3 -m venv "$tools"
        "$tools/bin/pip" install --quiet ziglang==0.15.* cargo-zigbuild==0.*
    fi
    rustup target add "$target"
    (cd "$root/frontend" && npm ci --no-fund --no-audit && npm run build)
    PATH="$tools/bin:$PATH" cargo zigbuild --release --locked --target "$target" \
        --manifest-path "$root/Cargo.toml"
}

configure() {
    ansible-playbook --inventory "$1," --extra-vars "domain=$2" "$root/deploy/playbook.yaml"
}

# 3001 is the port in playbook.yaml.
update() {
    build "$(ssh "$1" uname -m)"
    scp -q "$root/target/$target/release/food-diary" "$1:/tmp/food-diary.new"
    ssh "$1" 'set -e
        sudo install -m 755 /tmp/food-diary.new /usr/local/bin/food-diary.new && rm /tmp/food-diary.new
        sudo mv /usr/local/bin/food-diary.new /usr/local/bin/food-diary
        sudo systemctl enable --quiet food-diary && sudo systemctl restart food-diary
        for i in 1 2 3 4 5 6 7 8 9 10; do
            curl -fs -o /dev/null http://127.0.0.1:3001/api/health && echo "Online." && exit 0
            sleep 1
        done
        sudo journalctl -u food-diary -n 20 --no-pager >&2
        exit 1'
}

case "${1:-} $#" in
"configure 3") configure "$2" "$3" ;;
"update 2") update "$2" ;;
*) sed -n '2,4s/^# //p' "$0" >&2; exit 2 ;;
esac
