&lt;div align=&quot;center&quot;&gt;

# Mint

**Asistente de escritorio por voz y espacio de trabajo local, construido en Rust.**

*Controla tu música local, cambia tu fondo de pantalla, gestiona tareas y escribe notas en Markdown al estilo Obsidian con una sola llamada: `«Mint»`.*

&lt;/div&gt;

---

## Qué incluye Mint

Mint reúne en un solo programa rápido y ligero (compilado en **Rust**) herramientas diarias de productividad junto a un asistente personal activado por voz:

- **Música local:** Reproduce, pausa y controla tu biblioteca de audio almacenada directamente en tu computador.
- **Fondo de pantalla:** Cambia y administra el wallpaper de tu escritorio desde Mint o mediante comandos de voz.
- **Administrador de tareas:** Crea y organiza pendientes con su título y una descripción clara para cada tarea.
- **Notas Markdown:** Escribe y gestiona tus apuntes en archivos `.md` locales al estilo Obsidian.
- **Asistente personal (`«Mint»`):** Despierta al asistente en tu dispositivo diciendo **`Mint`** y dale órdenes en lenguaje natural, funcionando con un **modelo local** o conectado a una **API**.

---

## Cómo funciona

```text
  [ Voz: "Mint" ]
         │
         ▼
  [ Asistente Personal (Rust) ] ──► Modo Local o Modo API
         │
         ├──► Música local (reproducir, pausar, cambiar pista)
         ├──► Fondo de pantalla (cambiar wallpaper del sistema)
         ├──► Tareas (crear y listar pendientes con descripción)
         └──► Notas Markdown (abrir o crear archivos .md locales)
```

---

## Asistente dual: Modo Local vs. Modo API

| Aspecto | Modo Local | Modo API |
| :--- | :--- | :--- |
| **Privacidad** | Todo se procesa dentro de tu computador | Las peticiones se envían al proveedor de la API |
| **Internet** | Funciona 100 % offline | Requiere conexión activa a internet |
| **Recursos** | Depende de la RAM, CPU o VRAM de tu equipo | Consumo mínimo en tu máquina |
| **Configuración** | Ruta o servidor del modelo local | API Key y modelo en tu configuración |

---

## Ejemplos de órdenes con «Mint»

- `«Mint, pon mi música de estudio»` — Inicia o cambia la reproducción de tu música local.
- `«Mint, cambia el fondo de pantalla»` — Actualiza el wallpaper de tu escritorio.
- `«Mint, agrega la tarea: terminar módulo de audio»` — Crea un pendiente con su descripción en el administrador.
- `«Mint, crea una nota sobre Rust»` — Genera o abre una nota `.md` en tu carpeta de apuntes.

---

## Instalación y uso (Rust)

Asegúrate de tener instalado [Rust y Cargo](https://www.google.com/search?q=https%3A%2F%2Fwww.rust-lang.org%2F).

1. Clona el repositorio y compila el proyecto:

```bash
git clone [URL-de-tu-repositorio]
cd mint
cargo build --release
```

2. Crea tu archivo `.env` en la raíz del proyecto:

```env
MINT_MODE=local
MINT_WAKE_WORD=mint
MINT_MUSIC_DIR=[ruta/a/tu/musica]
MINT_NOTES_DIR=[ruta/a/tus/notas-markdown]
MINT_API_KEY=[tu-api-key-si-usas-modo-api]
MINT_LOCAL_MODEL=[nombre-o-ruta-del-modelo-local]
```

3. Ejecuta Mint con Cargo:

```bash
cargo run --release
```

---

## Licencia

Proyecto desarrollado en **Rust** · Licencia: `[MIT / GPL / por definir]`.
