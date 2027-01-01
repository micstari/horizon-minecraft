#!/usr/bin/env bash
# Sets up a Horizon dedicated server on Linux (x86_64 or arm64) for TLauncher and other offline accounts, end to
# end: it downloads the standalone server from this fork's releases (checked against the release's SHA256SUMS),
# puts the prepared game files in place, runs `horizon-server init` in offline mode with the whitelist on, starts
# the server once to check it comes up, and stops it again. Run it again any time: finished steps are skipped.
#
#   bash setup-tlauncher.sh --accept-eula --player YourName --op YourName
#   bash setup-tlauncher.sh --accept-eula --player Alex --player Sam --op Alex --world survival --dir ~/mc --service
#
# Options:
#   --accept-eula         You accept Minecraft's EULA (https://aka.ms/MinecraftEULA); needed to create the server
#   --player NAME         A player allowed in (the whitelist); repeat for more
#   --op NAME             The player who becomes operator
#   --world NAME          The world's name (default: world)
#   --seed SEED           The world seed (default: random)
#   --port N              The port (default: 25565)
#   --dir DIR             Where the server goes (default: ~/horizon-server)
#   --release TAG         The release to install (default: the latest)
#   --resources PATH      Game files you prepared already (a folder with horizon-prepare.json)
#   --minecraft-dir PATH  Your official Minecraft launcher folder (default: ~/.minecraft)
#   --server-jar PATH     The 26.4.1 server.jar, when you have it (otherwise it is downloaded from Mojang)
#   --download-java       Download a Java 25 runtime into DIR/java if preparing needs one (no sudo)
#   --link                Link reused game files instead of copying them (saves ~1 GB; breaks if they go away)
#   --no-test-run         Skip the one-time start and stop
#   --service             Start the server at login from now on (a systemd user unit)
#
# Game files: Horizon reads Minecraft's data from your own copy of the game, and it never downloads the game
# itself. This script uses the first of these it finds:
#   1. --resources PATH;
#   2. game files the Horizon launcher prepared already (its versions/*/.local/horizon-client/26.4.1);
#   3. Minecraft 26.4.1 from the official launcher (played once), prepared here with horizon-prepare, which needs
#      Java 25 and the free server.jar (downloaded from Mojang and checked against the SHA-1 Mojang lists);
#   4. otherwise it stops and explains how to get them (for example `horizon-launcher prepare --download`,
#      signed in with an account that owns the game).
# Offline mode lets anyone join under any name, so the whitelist is always on.
set -euo pipefail

REPO=micstari/horizon-minecraft
MC_VERSION=26.4.1
JAVA_MAJOR=25

DIR="$HOME/horizon-server"
TAG=latest
WORLD=world
SEED=
PORT=25565
OP=
PLAYERS=()
EULA=0
RESOURCES=
MCDIR="${HORIZON_MINECRAFT_DIR:-$HOME/.minecraft}"
SERVER_JAR=
DOWNLOAD_JAVA=0
LINK=0
TEST_RUN=1
SERVICE=0

say() { printf '\033[1m==>\033[0m %s\n' "$*"; }
warn() { printf 'setup: warning: %s\n' "$*" >&2; }
die() { printf 'setup: %s\n' "$*" >&2; exit 1; }
need_value() { [ $# -ge 2 ] && [ -n "$2" ] || die "$1 needs a value"; }

while [ $# -gt 0 ]; do
  case "$1" in
    --accept-eula) EULA=1; shift ;;
    --player) need_value "$@"; PLAYERS+=("$2"); shift 2 ;;
    --op) need_value "$@"; OP=$2; shift 2 ;;
    --world) need_value "$@"; WORLD=$2; shift 2 ;;
    --seed) need_value "$@"; SEED=$2; shift 2 ;;
    --port) need_value "$@"; PORT=$2; shift 2 ;;
    --dir) need_value "$@"; DIR=$2; shift 2 ;;
    --release) need_value "$@"; TAG=$2; shift 2 ;;
    --resources) need_value "$@"; RESOURCES=$2; shift 2 ;;
    --minecraft-dir) need_value "$@"; MCDIR=$2; shift 2 ;;
    --server-jar) need_value "$@"; SERVER_JAR=$2; shift 2 ;;
    --download-java) DOWNLOAD_JAVA=1; shift ;;
    --link) LINK=1; shift ;;
    --no-test-run) TEST_RUN=0; shift ;;
    --service) SERVICE=1; shift ;;
    -h|--help) sed -n '2,/^set -euo/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
    *) die "unknown option $1 (see --help)" ;;
  esac
done

case "$PORT" in ''|*[!0-9]*) die "--port needs a number" ;; esac
if [ -n "$OP" ] && [ ${#PLAYERS[@]} -gt 0 ]; then
  # The operator has to be able to join too.
  found=0
  for p in "${PLAYERS[@]}"; do [ "$p" = "$OP" ] && found=1; done
  [ $found = 1 ] || PLAYERS+=("$OP")
elif [ -n "$OP" ]; then
  PLAYERS=("$OP")
fi

for tool in curl tar sha256sum sha1sum; do
  command -v "$tool" >/dev/null || die "$tool is missing: install it with your package manager"
done

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

# ---------------------------------------------------------------------------------------------------- 1. system
[ "$(uname -s)" = Linux ] || die "this script is for Linux; see docs/hosting.md for other systems"
case "$(uname -m)" in
  x86_64|amd64) ARCH=x86_64; JARCH=x64 ;;
  aarch64|arm64) ARCH=arm64; JARCH=aarch64 ;;
  *) die "no Horizon server build for $(uname -m): only x86_64 and arm64 Linux" ;;
esac
# The server needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 36 and later); musl (Alpine) can't run it.
if ldd --version 2>&1 | grep -qi musl; then
  die "this system uses musl (Alpine?): the server needs glibc 2.35+. Use the Docker image (packaging/server/Dockerfile) instead"
fi
GLIBC=$(ldd --version 2>/dev/null | head -1 | grep -o '[0-9]\+\.[0-9]\+$' || true)
if [ -n "$GLIBC" ]; then
  major=${GLIBC%.*}; minor=${GLIBC#*.}
  if [ "$major" -lt 2 ] || { [ "$major" = 2 ] && [ "$minor" -lt 35 ]; }; then
    die "glibc $GLIBC is too old: the server needs 2.35 or newer (or use the Docker image)"
  fi
fi
say "Linux $ARCH, glibc ${GLIBC:-unknown}"

# ---------------------------------------------------------------------------------------------------- 2. server
ASSET="horizon-server-linux-$ARCH.tar.gz"
if [ "$TAG" = latest ]; then
  BASE="https://github.com/$REPO/releases/latest/download"
else
  BASE="https://github.com/$REPO/releases/download/$TAG"
fi
if [ -x "$DIR/horizon-server" ] && "$DIR/horizon-server" --version >/dev/null 2>&1; then
  say "Server already installed in $DIR ($("$DIR/horizon-server" --version)): skipping the download"
else
  say "Downloading $ASSET ($TAG release of $REPO)"
  curl -fL --progress-bar -o "$TMP/$ASSET" "$BASE/$ASSET" || die "could not download $BASE/$ASSET"
  curl -fsSL -o "$TMP/SHA256SUMS" "$BASE/SHA256SUMS" || die "could not download $BASE/SHA256SUMS"
  grep " $ASSET\$" "$TMP/SHA256SUMS" >"$TMP/sum" || die "SHA256SUMS has no entry for $ASSET"
  (cd "$TMP" && sha256sum -c --quiet sum) || die "$ASSET does not match its SHA-256: not installing it"
  say "Checksum OK; unpacking into $DIR"
  tar -xzf "$TMP/$ASSET" -C "$TMP"
  mkdir -p "$DIR"
  cp -a "$TMP/horizon-server-linux-$ARCH/." "$DIR/"
  "$DIR/horizon-server" --version >/dev/null 2>&1 \
    || die "the downloaded server doesn't start on this system ($DIR/horizon-server --version fails)"
fi
cd "$DIR"

# ---------------------------------------------------------------------------------------------------- 3. game files
prepared() { [ -d "$1" ] && ./horizon-prepare --check --output "$1" >/dev/null 2>&1; }

java_major() { # the Java major version of the java binary $1, or nothing
  "$1" -XshowSettings:properties -version 2>&1 | sed -n 's/^ *java\.specification\.version = //p' | head -1
}

find_java() { # sets JAVA_HOME to a Java $JAVA_MAJOR or newer, or returns 1
  local candidates=() c home v
  [ -n "${JAVA_HOME:-}" ] && candidates+=("$JAVA_HOME/bin/java")
  [ -x "$DIR/java/bin/java" ] && candidates+=("$DIR/java/bin/java")
  command -v java >/dev/null && candidates+=("$(command -v java)")
  for c in "${candidates[@]}"; do
    [ -x "$c" ] || continue
    v=$(java_major "$c")
    if [ -n "$v" ] && [ "${v%%.*}" -ge "$JAVA_MAJOR" ] 2>/dev/null; then
      home=$(dirname "$(dirname "$(readlink -f "$c")")")
      export JAVA_HOME="$home"
      return 0
    fi
  done
  return 1
}

download_java() { # Eclipse Temurin $JAVA_MAJOR into $DIR/java, checked against Adoptium's SHA-256
  local api="https://api.adoptium.net/v3"
  local meta="$TMP/jdk.json"
  say "Downloading Java $JAVA_MAJOR (Eclipse Temurin) into $DIR/java"
  curl -fsSL -o "$meta" \
    "$api/assets/latest/$JAVA_MAJOR/hotspot?architecture=$JARCH&image_type=jdk&os=linux&vendor=eclipse" \
    || die "could not reach api.adoptium.net"
  local link sum
  link=$(grep -o '"link": *"[^"]*\.tar\.gz"' "$meta" | head -1 | sed 's/.*"\(http[^"]*\)"/\1/')
  sum=$(grep -o '"checksum": *"[0-9a-f]\{64\}"' "$meta" | head -1 | grep -o '[0-9a-f]\{64\}')
  [ -n "$link" ] && [ -n "$sum" ] || die "no Java $JAVA_MAJOR build for linux $JARCH at Adoptium"
  curl -fL --progress-bar -o "$TMP/jdk.tar.gz" "$link" || die "could not download $link"
  echo "$sum  $TMP/jdk.tar.gz" | sha256sum -c --quiet || die "the Java download does not match its SHA-256"
  rm -rf "$DIR/java" && mkdir -p "$DIR/java"
  tar -xzf "$TMP/jdk.tar.gz" -C "$DIR/java" --strip-components=1
  export JAVA_HOME="$DIR/java"
}

json_block() { # the "$2": { ... } object of the minified or pretty JSON file $1, on one line
  tr -d '\n' <"$1" | grep -o "\"$2\": *{[^}]*}" | head -1
}
json_field() { # "$2": "value" from the text $1
  printf '%s' "$1" | grep -o "\"$2\": *\"[^\"]*\"" | head -1 | sed 's/.*: *"\(.*\)"/\1/'
}

put_in_place() { # copies (or links) the prepared folder $1 to ./resources
  local from
  from=$(readlink -f "$1")
  if [ -L resources ]; then rm resources
  elif [ -e resources ]; then mv resources "resources.old-$(date +%Y%m%d-%H%M%S)"
  fi
  if [ "$LINK" = 1 ]; then
    say "Linking resources -> $from"
    ln -s "$from" resources
  else
    say "Copying the game files from $from (about 1 GB)"
    cp -a "$from" resources
  fi
}

if prepared resources; then
  say "Game files already in $DIR/resources: skipping"
elif [ -n "$RESOURCES" ]; then
  prepared "$RESOURCES" || die "$RESOURCES is not a prepared $MC_VERSION folder (./horizon-prepare --check failed)"
  put_in_place "$RESOURCES"
else
  reuse=
  launcher_home="${HORIZON_LAUNCHER_HOME:-${XDG_DATA_HOME:-$HOME/.local/share}/horizon-launcher}"
  # Newest first, so the most recent launcher release's files win.
  while IFS= read -r candidate; do
    if prepared "$candidate"; then reuse=$candidate; break; fi
  done < <(ls -dt "$launcher_home"/versions/*/.local/horizon-client/"$MC_VERSION" 2>/dev/null || true)

  if [ -n "$reuse" ]; then
    say "Found game files the Horizon launcher prepared: $reuse"
    put_in_place "$reuse"
  elif [ -f "$MCDIR/versions/$MC_VERSION/$MC_VERSION.json" ]; then
    say "Preparing the game files from your Minecraft $MC_VERSION in $MCDIR"
    if [ -z "$SERVER_JAR" ]; then
      server=$(json_block "$MCDIR/versions/$MC_VERSION/$MC_VERSION.json" server)
      url=$(json_field "$server" url)
      sha1=$(json_field "$server" sha1)
      [ -n "$url" ] && [ -n "$sha1" ] || die "$MC_VERSION.json lists no server download: pass --server-jar PATH"
      say "Downloading the $MC_VERSION server.jar from Mojang"
      mkdir -p downloads
      SERVER_JAR="$DIR/downloads/server-$MC_VERSION.jar"
      curl -fL --progress-bar -o "$SERVER_JAR" "$url" || die "could not download $url"
      echo "$sha1  $SERVER_JAR" | sha1sum -c --quiet || die "server.jar does not match the SHA-1 Mojang lists"
    fi
    [ -f "$SERVER_JAR" ] || die "no server jar at $SERVER_JAR"
    if ! find_java; then
      if [ "$DOWNLOAD_JAVA" = 0 ] && [ -t 0 ]; then
        read -r -p "Preparing needs Java $JAVA_MAJOR, which isn't installed. Download it into $DIR/java? (y/N) " answer
        case "$answer" in [yY]*) DOWNLOAD_JAVA=1 ;; esac
      fi
      [ "$DOWNLOAD_JAVA" = 1 ] || die "preparing needs Java $JAVA_MAJOR: install it (for example your distribution's openjdk-$JAVA_MAJOR-jdk) or rerun with --download-java"
      download_java
    fi
    say "Using Java in $JAVA_HOME"
    PATH="$JAVA_HOME/bin:$PATH" ./horizon-prepare --prepare --server-jar "$SERVER_JAR" --minecraft-dir "$MCDIR" \
      --java-home "$JAVA_HOME" --output resources
    prepared resources || die "horizon-prepare finished but ./resources doesn't check out"
  else
    cat >&2 <<EOF
setup: no prepared Minecraft $MC_VERSION game files found. Horizon reads them from your own copy of the game;
get them one of these ways, then run this script again:
  - On a computer with the Horizon launcher: play $MC_VERSION once (it prepares the files), copy its
    versions/<release>/.local/horizon-client/$MC_VERSION folder here, and pass --resources PATH.
  - Install Minecraft Java $MC_VERSION with the official launcher and play it once; this script then prepares
    it (pass --minecraft-dir PATH if it isn't in ~/.minecraft).
  - With the Horizon launcher on this machine, signed in with an account that owns the game:
      horizon-launcher account sign-in && horizon-launcher prepare --download
EOF
    exit 1
  fi
fi

# ---------------------------------------------------------------------------------------------------- 4. init
if [ -f server.toml ]; then
  say "server.toml exists: the server is already set up (edit server.toml to change it)"
else
  [ "$EULA" = 1 ] || die "creating the server needs --accept-eula: it accepts Minecraft's EULA (https://aka.ms/MinecraftEULA)"
  [ ${#PLAYERS[@]} -gt 0 ] || die "name at least one player with --player NAME (the whitelist is on)"
  args=(init --eula --offline --whitelist --world "$WORLD" --port "$PORT" --yes)
  for p in "${PLAYERS[@]}"; do args+=(--player "$p"); done
  [ -n "$OP" ] && args+=(--op "$OP")
  [ -n "$SEED" ] && args+=(--seed "$SEED")
  say "Creating the server: offline mode (TLauncher accounts), whitelist: ${PLAYERS[*]}${OP:+, operator: $OP}"
  ./horizon-server "${args[@]}"
fi

# ---------------------------------------------------------------------------------------------------- 5. test run
if [ "$TEST_RUN" = 1 ]; then
  if ./horizon-server status --json 2>/dev/null | grep -q '"phase": *"running"'; then
    say "The server is already running: skipping the test run"
  else
    say "Starting the server once to check it comes up (the first start generates the world)"
    if ./horizon-server start; then
      ./horizon-server status || true
      ./horizon-server stop
    else
      ./horizon-server logs -n 40 || true
      die "the server didn't come up: see above, or $DIR/logs"
    fi
  fi
fi

# ---------------------------------------------------------------------------------------------------- 6. service
if [ "$SERVICE" = 1 ]; then
  say "Installing the start-at-login service"
  ./horizon-server service install
fi

IP=$(hostname -I 2>/dev/null | awk '{print $1}' || true)
[ -n "$IP" ] || IP="<this computer IP>"
PORT_NOW=$(sed -n 's/^port *= *\([0-9]*\).*/\1/p' server.toml | head -1)
cat <<EOF

Done. The server is in $DIR.
  Start it:        cd "$DIR" && ./horizon-server run        (Ctrl-C stops it)
  In background:   ./horizon-server start | status | logs -f | stop
  Add a player:    ./horizon-server cmd whitelist add NAME   (while it runs)
  Players join:    $IP:${PORT_NOW:-$PORT}   (open that port on your router for players outside your network)
Offline mode is on: anyone can use any name, so keep the whitelist on.
EOF
