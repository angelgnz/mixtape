# Mixtape

Sincronizador de música hacia tarjetas Micro SD / reproductores portátiles (DAP) y generador de listas de reproducción `.m3u8` / `.m3u`, con **CLI**, **TUI interactiva (`ratatui`)** y **aplicación de escritorio (`eframe`/`egui`)** compartiendo un mismo motor en Rust.

---

## Características principales

- **Motor compartido (`mixtape-core`)**: configuración, descubrimiento de red/dispositivos, sincronización con `rsync`, listas M3U/M3U8 y estadísticas.
- **Perfiles en `~/.config/mixtape/config.toml`**: múltiples orígenes (SMB o local) y destinos (Micro SD/USB por UUID o etiqueta, o ruta directa). Incluye una plantilla inicial `microsd` lista para adaptar con la IP de tu servidor SMB y el UUID de tu tarjeta.
- **Detección automática de SMB y almacenamiento**:
  - Detecta recursos SMB montados vía **GVFS** (Nautilus, Thunar, Nemo) y **KIO-FUSE** (Dolphin), con automontaje opcional usando `gio mount`.
  - Detecta tarjetas SD y unidades USB mediante `lsblk --json -b` (con opción de montar usando `udisksctl` / `gio`).
- **Sincronización segura con `rsync`**:
  - Progreso en tiempo real (`--info=progress2`), registro de cambios (`Nuevo`, `Actualizado`, `Borrado`), vista previa (`--dry-run`) y verificación previa de espacio libre en la SD.
  - Modo `--delete` opcional protegiendo siempre la carpeta `Playlists/`.
  - `--modify-window=1` por defecto para compatibilidad con FAT32/exFAT.
- **Generador M3U/M3U8 mejorado**:
  - Listas por **Artista**, **Álbum** (`Artista - Álbum`) y **Global** (`_All Tracks`).
  - Ordenamiento natural de pistas y discos (`1`, `2`, `10`, `CD1`, `CD2`, `CD10`).
  - Sanitización de caracteres problemáticos en FAT32/exFAT (`/ \ : * ? " < > |`) y cabecera `#EXTM3U` opcional.
- **Estadísticas de biblioteca**: conteo de pistas, artistas, álbumes, distribución por formato de audio y ranking de artistas por tamaño.
- **Localización y apariencia personalizable**: interfaz en **Español** e **Inglés** con detección automática del idioma y tema del sistema (`Seguir sistema`, `Claro`, `Oscuro`) y selector de color de acento desde el menú **Ajustes** (`Settings`) en la GUI o con atajos en la TUI.

---

## Requisitos

- **Sistema**: Linux con `rsync` y `lsblk` (util-linux).
- **Opcionales (automontaje)**: `gio` (gvfs/glib2) para recursos SMB y `udisksctl` para montar particiones extraíbles.
- **Compilación**: Rust (toolchain 2024 / Cargo).

---

## Instalación

### Repositorio de paquetes firmado (`angelgnz/packages`)

- **Ubuntu / Debian / Mint / Pop!_OS (`apt`)**:

  ```sh
  curl -fsSL https://angelgnz.github.io/packages/gpg.key | sudo gpg --dearmor -o /usr/share/keyrings/angelgnz-packages.gpg
  echo "deb [arch=amd64 signed-by=/usr/share/keyrings/angelgnz-packages.gpg] https://angelgnz.github.io/packages/apt stable main" | sudo tee /etc/apt/sources.list.d/angelgnz-packages.list
  sudo apt update && sudo apt install mixtape
  ```

- **Fedora Workstation (`dnf`)**:

  ```sh
  sudo curl -fsSL https://angelgnz.github.io/packages/rpm/angelgnz-packages.repo -o /etc/yum.repos.d/angelgnz-packages.repo
  sudo dnf install mixtape
  ```

- **Fedora Atomic / Silverblue (`rpm-ostree`)**:

  ```sh
  sudo curl -fsSL https://angelgnz.github.io/packages/rpm/angelgnz-packages.repo -o /etc/yum.repos.d/angelgnz-packages.repo
  rpm-ostree install mixtape
  ```

- **openSUSE (`zypper`)**:

  ```sh
  sudo rpm --import https://angelgnz.github.io/packages/gpg.key
  sudo zypper ar -f https://angelgnz.github.io/packages/rpm angelgnz-packages
  sudo zypper refresh && sudo zypper in mixtape
  ```

- **Arch Linux / EndeavourOS / CachyOS (`pacman`)**:

  ```sh
  curl -fsSL https://angelgnz.github.io/packages/gpg.key | sudo pacman-key --add -
  sudo pacman-key --lsign-key 4663D045FAB8BFB786EFCDE1246A5814FD9D8BB8
  grep -qxF '[angelgnz]' /etc/pacman.conf || printf '\n[angelgnz]\nSigLevel = Required DatabaseOptional\nServer = https://angelgnz.github.io/packages/arch/$arch\n' | sudo tee -a /etc/pacman.conf
  sudo pacman -Syu mixtape
  ```

### Paquetes precompilados (GitHub Releases)

Descarga el instalador correspondiente desde [GitHub Releases](../../releases):

- **Debian / Ubuntu**: `sudo apt install ./mixtape_*_amd64.deb`
- **Fedora / RHEL / openSUSE**: `sudo dnf install ./mixtape-*.x86_64.rpm`
- **Arch Linux**: `sudo pacman -U mixtape-*.pkg.tar.zst` (o compila con `makepkg -si` desde [packaging/arch/PKGBUILD](packaging/arch/PKGBUILD))
- **AppImage universal**: `chmod +x mixtape-*-x86_64.AppImage && ./mixtape-*-x86_64.AppImage`
- **Tarball universal**: extrae `mixtape-*-linux-x86_64.tar.gz` y ejecuta `sudo ./install.sh` (o `PREFIX="$HOME/.local" ./install.sh`)

### Nix Flake

```sh
nix run github:angelgnz/mixtape
```

---

## Compilación desde fuente

```bash
git clone https://github.com/angelgnz/mixtape.git
cd mixtape
cargo build --release --locked
```

Para instalar ambos binarios con el script incluido:

```bash
sudo ./packaging/install.sh
```

---

## Configuración (`~/.config/mixtape/config.toml`)

Puedes generar el archivo inicial con:

```bash
mixtape profiles init
```

Ejemplo multi-perfil:

```toml
active_profile = "microsd"

[ui]
language = "system" # "system" | "es" | "en"
theme = "system"    # "system" | "light" | "dark"
accent = "#C85A32"

[profiles.microsd]
description = "Micro SD principal desde servidor SMB local"

[profiles.microsd.source]
kind = "smb"
server = "192.168.1.100"
share = "music"
subpath = ""
auto_mount = true

[profiles.microsd.destination]
kind = "device"
uuid = "XXXX-XXXX"
fallback_path = "/run/media/user/MUSIC_SD"

[profiles.microsd.sync]
delete = false
modify_window = 1
update_only = true
exclude = [".Trash-*", "System Volume Information/", "$RECYCLE.BIN/", "*.tmp", "._*", ".DS_Store"]

[profiles.microsd.playlists]
enabled = true
format = "m3u8"
directory = "Playlists"
extended_header = true
relative_prefix = "../"
generate_artist = true
generate_album = true
generate_all = true
all_tracks_name = "_All Tracks"
clean_existing = true
extensions = ["mp3", "flac", "m4a", "wav", "ogg", "opus", "aac", "alac", "wma"]

[profiles.dap_viaje]
description = "Copia compacta en USB local"

[profiles.dap_viaje.source]
kind = "local"
path = "/home/user/Music"

[profiles.dap_viaje.destination]
kind = "device"
label = "DAP_SD"
```

También puedes usar la variable de entorno `MIXTAPE_CONFIG` o el flag `--config <RUTA>` para cargar otro archivo de configuración.

---

## Uso CLI y GUI

```bash
# Abrir la TUI interactiva (por defecto)
mixtape

# Abrir la interfaz gráfica de escritorio (incluye vista "Ajustes" / "Settings" para idioma y apariencia)
mixtape-gui

# Forzar idioma temporalmente (--lang system|es|en en CLI, TUI y GUI)
mixtape --lang en devices
mixtape-gui --lang en

# Simular sincronización y validar espacio antes de copiar
mixtape sync --dry-run --m3u

# Vista previa detallada agrupada por cambios
mixtape preview --delete

# Sincronizar realmente y generar playlists
mixtape sync --m3u

# Generar solo las listas M3U8/M3U en el destino
mixtape playlists

# Listar dispositivos extraíbles y estado del montaje SMB
mixtape devices
mixtape devices --all

# Estadísticas de la biblioteca en destino o en origen
mixtape stats --target dest
mixtape stats --target source

# Gestionar perfiles
mixtape profiles list
mixtape profiles show
mixtape profiles use dap_viaje
```

---

## Atajos en la TUI

| Tecla | Acción |
| --- | --- |
| `Tab` / `Shift+Tab` / `1`-`4` | Cambiar entre pestañas (Sincronización, Dispositivos, Estadísticas, Perfiles) |
| `p` | Rotar el perfil activo |
| `T` / `A` | Rotar tema (`Seguir sistema` / `Claro` / `Oscuro`) y color de acento |
| `L` | Rotar idioma (`Seguir sistema` / `Español` / `English`) |
| `d` / `m` / `x` | Alternar `--dry-run`, generación de playlists y `--delete` |
| `s` / `Enter` | Iniciar sincronización (o simulación si `Dry-Run` está activo) |
| `v` | Ejecutar vista previa (`--dry-run`) |
| `g` | Generar solo playlists en el destino |
| `r` | Refrescar rutas/dispositivos (o escanear en Estadísticas) |
| `c` | Cancelar la tarea en curso |
| `a` / `o` / `u` | En Dispositivos: ver todos / montar partición / montar SMB con `gio` |
| `Enter` (en Dispositivos) | Asignar el dispositivo seleccionado al perfil activo y guardar |
| `t` (en Estadísticas) | Alternar objetivo entre Destino (SD) y Origen |
| `f` / `e` / `1`-`3` / `n` / `w` | En Perfiles: formato, `#EXTM3U`, tipos de playlist, clonar y guardar `config.toml` |
| `j` / `k` / `↑` / `↓` | Desplazar tablas y registros |
| `?` / `q` | Mostrar ayuda / Salir |
