#!/bin/sh
# Runs the food diary on a Debian server with nginx. <host> is anything `ssh` accepts, with sudo.
#   deploy/server.sh configure <host> <domain> [demo]   set up the server, with the public demo on or off
#   deploy/server.sh update    <host>                   build the current code and put it online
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
    ansible-playbook --inventory "$1," --extra-vars "domain=$2 demo=$3" "$root/deploy/playbook.yaml"
}

# Runs on the server. Copies the diary first, and puts both the old program and the copy back if the new
# version doesn't answer. The diary is stopped meanwhile, so no entry can get lost.
replace='set -eu
    program=/usr/local/bin/food-diary
    db=/var/lib/food-diary/food-diary.db
    copy=/var/lib/food-diary/before-update.db

    start() {
        sudo systemctl enable --quiet food-diary && sudo systemctl start food-diary
        address=$(systemctl show food-diary -p Environment | grep -o "FOOD_DIARY_LISTEN=[^ ]*" | cut -d= -f2)
        for i in 1 2 3 4 5 6 7 8 9 10; do
            curl -fs -o /dev/null "http://$address/api/health" && return
            sleep 1
        done
        return 1
    }

    sudo install -m 755 /tmp/food-diary.new $program.new && rm /tmp/food-diary.new
    if ! sudo test -e $db; then
        sudo mv $program.new $program
        start && echo "Online." && exit
        sudo journalctl -u food-diary -n 20 --no-pager >&2
        exit 1
    fi

    sudo systemctl stop food-diary
    sudo rm -f $copy
    if ! sudo -u food-diary $program --db $db backup $copy; then
        sudo systemctl start food-diary
        echo "Nothing was changed, because the diary could not be copied." >&2
        exit 1
    fi
    sudo cp -p $program $program.previous
    sudo mv $program.new $program
    start && echo "Online." && exit

    sudo journalctl -u food-diary -n 20 --no-pager >&2
    sudo systemctl stop food-diary
    sudo mv $program.previous $program
    sudo rm -f $db-wal $db-shm
    sudo -u food-diary cp $copy $db
    start && echo "The new version did not start, so the previous one is back." >&2
    exit 1'

update() {
    build "$(ssh "$1" uname -m)"
    scp -q "$root/target/$target/release/food-diary" "$1:/tmp/food-diary.new"
    ssh "$1" "$replace"
}

case "${1:-} $#" in
"configure 3") configure "$2" "$3" false ;;
"configure 4") [ "$4" = demo ] && configure "$2" "$3" true ;;
"update 2") update "$2" ;;
*) sed -n '2,4s/^# //p' "$0" >&2; exit 2 ;;
esac
