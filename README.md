<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/media/readme/title-dark.png">
    <img src="docs/media/readme/title-light.png" alt="Horizon" width="320">
  </picture>
</p>

<p align="center">
  <b>Minecraft 26.4.1, rewritten from scratch in Rust.</b><br>
  Play on existing worlds and servers.
</p>

<p align="center">
  <a href="https://playhorizon.dev/download"><img src="docs/media/readme/download-button.png" alt="Download the Horizon launcher for Windows, macOS and Linux" width="400"></a><br>
  <sub>You need your own copy of Minecraft: Java Edition. Download Horizon only from playhorizon.dev or this repository's <a href="https://github.com/horizon-rust/horizon/releases">Releases</a>. Other sources are not Horizon. See <a href="docs/security.md#official-download-sources">official download sources</a>.</sub>
</p>

<p align="center">
  <a href="https://playhorizon.dev/docs/install"><b>Install guide</b></a> ·
  <a href="https://playhorizon.dev/docs/"><b>Docs</b></a> ·
  <a href="https://playhorizon.dev/mods"><b>Mods</b></a> ·
  <a href="docs/design/mod-api/roadmap.md"><b>Modding Roadmap</b></a> ·
  <a href="#official-smp"><b>SMP</b></a> ·
  <a href="https://discord.gg/playhorizon"><b>Discord</b></a>
</p>

<p align="center">
  <img src="docs/media/readme/hero-lookout.webp" alt="A player's view from a wooden lookout over a village: a friend in diamond armour sneaks at the edge while a creeper flashes white behind her, another friend rides a horse between the houses below, and forest, snowy peaks and the sea run to the horizon" width="100%">
</p>

<p align="center">
  <img src="docs/media/readme/signs.webp" alt="Three wooden signs: 3.5x faster start than modded Java, 38 percent more FPS than Java with Sodium, and a mod API to port your mods to Rust" width="100%">
</p>

<p align="center">
  <sub>*<a href="benchmarks/perf/windows-9800x3d-5080-2026-10-29.md">October 2026 benchmark</a> of Horizon v0.2.97 against Java Edition 26.3 with Sodium, Lithium, FerriteCore and ImmediatelyFast on a Ryzen 7 9800X3D with an RTX 5080. More computers on the <a href="https://playhorizon.dev/benchmarks">benchmarks page</a>.</sub>
</p>

<h2 align="center">Official SMP</h2>

<p align="center">
  Our community survival server at <code>play.playhorizon.dev</code> runs on Horizon's own Rust server.<br>
  Everyone is welcome with Horizon or a compatible 26.4.1 client.
</p>

<h2 align="center">What you get</h2>

- **Vanilla Minecraft:** survival, creative and hardcore in every dimension, with vanilla terrain, mobs, villagers and redstone. Your existing worlds open as they are.
- **Multiplayer:** join vanilla and Horizon servers, play over LAN, or share a local world with friends by invite code. You can [host a server](https://playhorizon.dev/docs/hosting) too.
- **Mods & shaders:** Horizon's own mod system (content, native Rust, and sandboxed WebAssembly `.hmod` packages) plus WGSL shader packs. Browse the [catalogue](https://playhorizon.dev/mods), read the [Modding Book](docs/modding/src/introduction.md), or check the [Modding Roadmap](docs/design/mod-api/roadmap.md).
- **Beyond vanilla:** terrain up to 1,024 chunks away, HDR, controller support, graphics presets and dynamic lights.
- **Dedicated server:** Rust server software built for high performance, low memory usage, and near-instant startup. See the [server benchmarks](docs/performance/server-benchmarks.md).

<h2 align="center">What you need</h2>

- **Your own copy of Minecraft: Java Edition.** Horizon ships no Minecraft files. Sign in with a Microsoft account that owns Java Edition. The launcher can reuse a 26.4.1 installation or download the files it needs from Mojang.
- **Windows, macOS or Linux:** Windows on x64 or ARM64, macOS 12 or later, Linux on x86-64.

<h2 align="center">Host a server on Linux (TLauncher / offline accounts)</h2>

The standalone server runs on Linux x86_64 and arm64 with glibc 2.35 or newer (Ubuntu 22.04, Debian 12 and later). One script does the whole setup: it downloads the server from this fork's [latest release](https://github.com/micstari/horizon-minecraft/releases/latest) (checked against `SHA256SUMS`), puts the game files in place, creates the server in offline mode with the whitelist on, and starts it once to check it works. Run it again any time: finished steps are skipped.

```sh
curl -fsSLO https://raw.githubusercontent.com/micstari/horizon-minecraft/main/packaging/server/setup-tlauncher.sh
bash setup-tlauncher.sh --accept-eula --player YourName --op YourName
# more players, another folder, start at login:
bash setup-tlauncher.sh --accept-eula --player Alex --player Sam --op Alex --world survival --dir ~/mc --service
```

`--accept-eula` accepts [Minecraft's EULA](https://aka.ms/MinecraftEULA); `bash setup-tlauncher.sh --help` lists every option. Then:

```sh
cd ~/horizon-server
./horizon-server run                          # in the foreground; Ctrl-C stops it
./horizon-server start                        # or in the background: status, logs -f, stop
./horizon-server cmd whitelist add Friend     # let another player in
```

Players connect to `<your IP>:25565`. Offline mode lets anyone use any name, so keep the whitelist on.

**Game files.** Horizon reads Minecraft's data from your own copy of the game and never downloads it. The script reuses files the Horizon launcher already prepared, or prepares them from Minecraft 26.4.1 installed with the official launcher (played once; `--minecraft-dir PATH` if it isn't in `~/.minecraft`). That needs Java 25 (`--download-java` fetches one into the server folder) and Mojang's free `server.jar`, which the script downloads. Prepared the files on another computer? Copy the folder over and pass `--resources PATH`.

<details>
<summary>Bring a world from a Java (vanilla) server</summary>

Horizon reads vanilla worlds as they are: nothing to convert. Back up the old server folder first.

```sh
cp -a ~/old-java-server ~/old-java-server.backup

# Either run Horizon in the old server folder: the world, server.properties, whitelist.json and ops.json stay
cd ~/horizon-server
./horizon-server --dir ~/old-java-server init --eula --offline --whitelist --player YourName --op YourName --yes
ln -s ~/horizon-server/resources ~/old-java-server/resources
./horizon-server --dir ~/old-java-server run

# Or copy only the world into an existing Horizon server (stopped), then set name = "world" under [world] in server.toml
cp -a ~/old-java-server/world ~/horizon-server/world
```

- `init` keeps the world that `level-name` in the old `server.properties` names (usually `world`) and imports that file's settings.
- Player inventories and positions carry over only if the old server also had `online-mode=false`. An online-mode server stored them under Microsoft account IDs, so in offline mode players start with empty inventories, though builds and chests stay.
- The world must be from Minecraft 26.4.1 or older; older worlds are upgraded when they load (hence the backup). Paper or Spigot plugins and their data don't carry over.

</details>

<details>
<summary>The same setup by hand</summary>

```sh
ARCH=x86_64                                   # or arm64 (uname -m says aarch64)
curl -fLO https://github.com/micstari/horizon-minecraft/releases/latest/download/horizon-server-linux-$ARCH.tar.gz
curl -fLO https://github.com/micstari/horizon-minecraft/releases/latest/download/SHA256SUMS
grep " horizon-server-linux-$ARCH.tar.gz$" SHA256SUMS | sha256sum -c
tar xzf horizon-server-linux-$ARCH.tar.gz && cd horizon-server-linux-$ARCH

# Game files: copy a prepared 26.4.1 folder (the Horizon launcher keeps one in
# ~/.local/share/horizon-launcher/versions/<release>/.local/horizon-client/26.4.1) ...
cp -a /path/to/prepared/26.4.1 resources
# ... or prepare them from your official-launcher Minecraft 26.4.1 (needs Java 25):
curl -fLo server.jar "$(tr -d '\n' < ~/.minecraft/versions/26.4.1/26.4.1.json | grep -o '"server": *{[^}]*}' | grep -o 'https://[^"]*')"
./horizon-prepare --prepare --server-jar server.jar --output resources

./horizon-server init --eula --offline --whitelist --player YourName --op YourName --yes
./horizon-server run
```

</details>

<h2 align="center">Made by the Horizon Team</h2>

<table align="center">
  <tr>
    <td align="center" width="140"><a href="https://github.com/kacpherek"><img src="https://github.com/kacpherek.png?size=160" width="80" alt="Kacper"><br><b>Kacper</b></a></td>
    <td align="center" width="140"><a href="https://github.com/Online5277"><img src="https://github.com/Online5277.png?size=160" width="80" alt="Cosmic"><br><b>Cosmic</b></a></td>
    <td align="center" width="140"><a href="https://github.com/levzzz5154"><img src="https://github.com/levzzz5154.png?size=160" width="80" alt="levzzz"><br><b>levzzz</b></a></td>
    <td align="center" width="140"><a href="https://github.com/rdbtCVS"><img src="https://github.com/rdbtCVS.png?size=160" width="80" alt="rdbt"><br><b>rdbt</b></a></td>
    <td align="center" width="140"><a href="https://github.com/dezer-x"><img src="https://github.com/dezer-x.png?size=160" width="80" alt="Anthony S"><br><b>Anthony S</b></a></td>
    <td align="center" width="140"><a href="https://github.com/NikitaMGrimm"><img src="https://github.com/NikitaMGrimm.png?size=160" width="80" alt="Nikita"><br><b>Nikita</b></a></td>
    <td align="center" width="140"><a href="https://github.com/ludovic111"><img src="https://github.com/ludovic111.png?size=160" width="80" alt="Ludovic Marie"><br><b>Ludovic Marie</b></a><br><sub>Founder</sub></td>
  </tr>
</table>

<p align="center">
  <sub>and everyone who has contributed</sub><br><br>
  <a href="https://github.com/horizon-rust/horizon/graphs/contributors">Everyone who has contributed to Horizon</a>
</p>

<p align="center">
  <sub>Sponsored by</sub><br><br>
  <a href="https://blacksmith.sh"><img src="docs/media/readme/blacksmith.png" alt="CI powered by Blacksmith" width="280" align="middle"></a>
  &nbsp;&nbsp;&nbsp;&nbsp;
  <a href="https://coderabbit.link/horizon">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/media/readme/coderabbit-dark.png">
      <source media="(prefers-color-scheme: light)" srcset="docs/media/readme/coderabbit-light.png">
      <img src="docs/media/readme/coderabbit-light.png" alt="Code reviews by CodeRabbit" width="260" align="middle">
    </picture>
  </a>
</p>

<p align="center">
  <a href="docs/native-client.md#run-from-a-checkout"><b>Build guide</b></a> ·
  <a href="docs/README.md"><b>Developer docs</b></a> ·
  <a href="CONTRIBUTING.md"><b>Contributing</b></a> ·
  <a href="GOVERNANCE.md"><b>Governance</b></a> ·
  <a href="https://opencollective.com/horizonrust"><b>Sponsor</b></a>
</p>

<sub>Horizon is released under the [GNU LGPL, version 3 or later](LICENSE), for the project's original work. Code merged before the move from MIT stays available under the [MIT licence](LICENSES/MIT.txt). Dependencies keep their own licences, see the [notices](THIRD_PARTY_NOTICES.md). Founded by [Ludovic Marie](https://lu4ovic.com) and built by the Horizon Team and [its contributors](https://github.com/horizon-rust/horizon/graphs/contributors) (GitLab period: [credits](docs/gitlab-period-credits.md)). You can support it on [Open Collective](https://opencollective.com/horizonrust) (fiscally hosted by [Open Source Collective](https://opencollective.com/opensource)), where every income and expense is public.</sub>

<sub>NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT. Minecraft is a trademark of Mojang Synergies AB; its code and assets belong to Mojang and Microsoft under the [Minecraft EULA](https://www.minecraft.net/en-us/eula).</sub>
