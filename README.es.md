<p align="center">
  <img src="icon.png" alt="workspace-companion Logo" width="120" />
</p>

# Worktree & Workspace Companion

[English](README.md) | [Español](README.es.md)

[![CI](https://github.com/AnaCataVC/workspace-companion/actions/workflows/ci.yml/badge.svg)](https://github.com/AnaCataVC/workspace-companion/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-1.97%2B-orange?style=flat&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-blue?style=flat&logo=tauri&logoColor=white)](https://v2.tauri.app)
[![Svelte 5](https://img.shields.io/badge/Svelte-v5-ff3e00?style=flat&logo=svelte&logoColor=white)](https://svelte.dev)
[![TailwindCSS](https://img.shields.io/badge/TailwindCSS-v3-38bdf8?style=flat&logo=tailwindcss&logoColor=white)](https://tailwindcss.com)
[![GitHub CLI](https://img.shields.io/badge/GitHub%20CLI-Integrated-2088FF?style=flat&logo=github&logoColor=white)](https://cli.github.com)
[![License](https://img.shields.io/badge/License-MIT-green?style=flat)](LICENSE)

---

### 1. Descripción del Proyecto
**Worktree & Workspace Companion** es una micro-herramienta nativa y ultra-ligera residente en la bandeja del sistema (*System Tray*) de Windows con ventana flotante estilo Spotlight, diseñada para potenciar la productividad gestionando Git Worktrees y múltiples cuentas de GitHub CLI.

#### ✨ Funcionalidades Principales:
- 📊 **Dashboard de Worktrees Activos**: Escanea repositorios locales y muestra worktrees, ramas, hashes de commit y estados sin parpadeos de consola.
- 💻 **Lanzadores Independientes de IDE y Terminal**: Lanzamiento configurable en 1 clic para editores de código (VS Code, Antigravity IDE, Cursor, Windsurf) y consolas (Windows Terminal, PowerShell, CMD, Git Bash, AGY CLI) con toggle opcional para mostrar u ocultar el botón de terminal.
- 🧹 **Limpiador Seguro de Worktrees Huérfanos**: Detecta ramas mergeadas o eliminadas remotamente con validación previa de cambios sin commitear para evitar pérdida accidental de código.
- 🌿 **Limpiador de Ramas y Cajón Inline por Repositorio**: Inspecciona ramas locales sin worktree directamente dentro de la tarjeta de cada repositorio (cajón desplegable para crear un worktree o borrar una rama obsoleta en 1 clic) o usa la vista dedicada **Branches** para limpieza masiva multi-repositorio compartiendo filtros por `@cuenta`. La rama por defecto y las ramas activas están estrictamente protegidas.
- 🔄 **Conmutador de Cuentas GitHub CLI en 1 Clic**: Lee perfiles locales de `hosts.yml` en `< 1 ms` sin latencia de red y alterna de inmediato entre cuentas de trabajo y personales (`gh auth switch`).
- ⚡ **Sync to Main en 1 Clic y Acciones Rápidas en 2 Zonas**: Lleva todos los repositorios vigilados (o el subconjunto filtrado activo) a `main`/`master` ejecutando `git fetch --all --prune` + `git pull --ff-only` en 1 clic —omitiendo de forma segura worktrees sucios o ramas bloqueadas y agrupando credenciales `gh auth` por `@cuenta`—, junto con los preajustes acotados de limpieza masiva (`Discard Changes`, `Nuke Worktrees`, `Clean Branches` y `Total Fresh Start`) protegidos por auditoría previa e interruptores armados.
- 🪟 **Ventana de Escritorio con System Tray y Suspensión de Memoria**: Permanece silenciosamente en la bandeja del sistema suspendiendo la memoria de WebView2 (`TrySuspend` + objetivo de memoria reducido) al ocultarse y reactivándose al instante junto al ícono del tray.
  - **Mostrar/ocultar**: un clic en el ícono del tray, o **Alt+Space** desde cualquier lugar (atajo global; si otra aplicación ya lo usa, el tray sigue funcionando).
  - **Ocultar**: la **X** de la ventana y **Esc** (sin ningún diálogo abierto) ocultan el panel en la bandeja en vez de cerrar la aplicación; para salir, usa el menú del tray.
  - **Siempre visible (Pin)**: la ventana permanece visible como una aplicación estándar sin desaparecer al moverla o cambiar de foco; el botón **Pin** alterna *Always on Top* para mantenerla encima de otras ventanas. El estado del pin se guarda y se restaura al volver a abrir la aplicación.

#### 🎬 Interfaz Visual del Producto:
Cada fila de worktree muestra en paralelo el **Badge de Rama Git** (botón interactivo para alternar ramas a la izquierda) y la **Carpeta Física** (nombre del directorio a la derecha referenciado por herramientas CLI y agentes de IA):
```text
┌──────────────────────────────────────────────────────────────────────────┐
│ [Icon] WORKSPACE COMPANION             [▦/▤ View] [+ New] [@gh-user] [⚙] [⚡] [📌] [↻]│ Top Toolbar
├──────────────────────────────────────────────────────────────────────────┤
│ 🔍 Filter worktree, branch or path...                                    │ Quick Search
├──────────────────────────────────────────────────────────────────────────┤
│ [📁 workspace-companion] [3 worktrees] [@AnaCataVC]        [Select All] [🧹 Clean]│ Encabezado de Repo
│                                                                          │
│  ⚓ [ ⎇ main ▼ ]             workspace-companion  [● clean]      [🚀] [>_] [📁]    │ Worktree Principal
│  ├─ [ ⎇ feat/e2e-benchmarks▼] companion-benchmarks [▲ Orphan]     [🚀] [>_] [📁] [🗑]│ Worktree Vinculado 1
│  └─ [ ⎇ fix/lock-safety   ▼] companion-safety     [● dirty (2)]  [🚀] [>_] [📁] [🗑]│ Worktree Vinculado 2
│                                                                          │
│  [+ Fast Worktree: branch-name                       ] [⚡ Create & Launch]│ Creador Rápido
├──────────────────────────────────────────────────────────────────────────┤
│ [ 2 worktrees seleccionados ]                     [✕ Cancel] [🗑 Delete Selected]│ Barra Flotante de Lote
└──────────────────────────────────────────────────────────────────────────┘
```
Para conocer el desglose detallado de todos los botones de la barra de herramientas, indicadores de estado y modos de vista, consulta la **[Guía de Interfaz de Usuario y Navegación](docs/ui-guide.md)**.

---

### 2. Modelo de Seguridad y Guardas de Protección de Datos

Workspace Companion automatiza operaciones Git de alto impacto sin arriesgar la integridad del repositorio ni perder trabajo no guardado:

1. 🛡️ **Guarda Preventiva de Estado Sucio (*Dirty-State Preflight*)**: Antes de eliminar cualquier worktree o cambiar de rama, el motor ejecuta una inspección no destructiva vía `git status --porcelain`. Los worktrees con cambios no commiteados, unstaged o archivos sin seguimiento quedan protegidos contra borrado a menos que se sobreescriba explícitamente en dos pasos.
2. 🔍 **Auditoría de Commits sin Pushear y Sincronización Remota**: Antes de ejecutar operaciones masivas de limpieza (en Quick Actions o Limpiador de Ramas), el sistema audita commits contra upstream (`@{u}`) y destinos de push (`@{push}`). Cualquier commit local no publicado se resalta en el resumen de impacto con conteo de commits y autoría.
3. 🔒 **Invariantes de Protección para Ramas Activas y por Defecto**: La rama por defecto del repositorio (`main` / `master`) y cualquier rama activa vinculada a un worktree abierto gozan de protección estricta. No pueden eliminarse bajo ninguna circunstancia, ni forzando el borrado.
4. 🔄 **Revalidación Dinámica contra el Último Estado**: El estado real de los directorios se revalida contra el sistema de archivos inmediatamente antes de iniciar el borrado en lote, evitando condiciones de carrera contra selecciones de vista desactualizadas.
5. ⏱️ **Barreras de Confirmación y Armado en Dos Fases**: Las limpiezas masivas de alto impacto exigen confirmaciones armadas: los preajustes destructivos requieren una espera de 3 segundos o confirmación explícita escribiendo `"RESET"` o `"FORCE"`.
6. 📁 **Rutas Largas en Windows y Eliminación Resiliente en Disco**: Para prevenir errores `Filename too long` (`ENAMETOOLONG`) o `AccessDenied (os error 5)` en árboles profundos (como `node_modules` anidados), la limpieza en disco utiliza sintaxis verbatim de Windows (`\\?\`), retira atributos `READONLY` antes del borrado y desenlaza symlinks/junctions de manera segura sin recorrer recursivamente árboles ajenos.

---

### 3. Tecnologías Utilizadas
- **Backend**: Rust 1.97+, Tauri v2 (`TrayIconBuilder`, `tauri-plugin-positioner`, `tauri-plugin-global-shortcut`, `tauri-plugin-single-instance`).
- **Frontend**: Svelte 5, TypeScript, Tailwind CSS, Lucide Icons.
- **Integración con el SO**: Protocolos Porcelain y `for-each-ref` de Git, GitHub CLI (`gh` + lectura local de `hosts.yml`), Win32 `CREATE_NO_WINDOW` y APIs de suspensión de memoria de WebView2 (`ICoreWebView2_3::TrySuspend`).

---

### 4. Aprendizajes Clave y Decisiones Arquitectónicas
- **Ergonomía de subprocesos en Windows**: Suprimir ventanas de consola emergentes al invocar `git` y `gh` en segundo plano mediante flags Win32 (`CREATE_NO_WINDOW`).
- **Disambiguación entre IDE y CLI**: Diferenciar entre aplicaciones GUI de escritorio (ej. `Antigravity.exe`) y utilidades CLI auxiliares (`agy.exe`) —resolviendo `PATH` directamente en Rust sin invocar `where.exe`— para un lanzamiento instantáneo y sin consola.
- **Migración resiliente de configuración**: Uso de `#[serde(default)]` en Rust y nullish coalescing en TypeScript para garantizar compatibilidad hacia atrás total y prevenir fallos de deserialización al extender el esquema de configuración.
- **Guardas de seguridad en herramientas destructivas**: Validación preventiva obligatoria (`git status --porcelain`) antes de ejecutar `git worktree remove`, junto con propagación *fail-closed* si falla la verificación de referencias antes de eliminar ramas.
- **Consulta unificada en un paso y actualizaciones parciales**: Resolver la rama principal inspeccionando `.git/` en memoria (`0` subprocesos) y consolidar ramas, estado `[gone]`, alcance de merge y metadatos de commit en una única llamada `git for-each-ref` reduce entre **15x y 30x** los subprocesos en repositorios con múltiples worktrees ([ver benchmark reproducible](docs/benchmarks/context-caching-benchmark.md)); parchar el estado en memoria y agrupar eventos con `requestAnimationFrame` mantiene la interfaz fluida sin re-escaneos completos.
- **Concurrencia acotada y suspensión de WebView2**: Ejecutar operaciones Git entre repositorios sobre un pool Rayon acotado (`2..=6` hilos) manteniendo secuencialidad estricta dentro de cada repositorio evita colisiones de `.git/index.lock` y picos de CPU en Windows Defender, mientras `ICoreWebView2_3::TrySuspend` reduce la RAM en segundo plano en la bandeja del sistema.

---

### 5. Compilación, Ejecución y Pruebas Automatizadas

#### Requisitos Previos
- [Node.js](https://nodejs.org/) (v20+ recomendado) y `npm`
- [Rust & Cargo](https://rustup.rs/) (v1.80+)
- [Git](https://git-scm.com/) y [GitHub CLI](https://cli.github.com/)

#### Instalación y Desarrollo
```powershell
# 1. Clonar el repositorio
git clone https://github.com/AnaCataVC/workspace-companion.git
cd workspace-companion

# 2. Instalar dependencias
npm install

# 3. Ejecutar en modo desarrollo con Tauri (Hot Module Reloading)
npx tauri dev

# 4. Vista previa local del frontend
npm run dev
```

#### Pruebas Automatizadas y Verificación
Workspace Companion implementa una pirámide integral de pruebas automatizadas que abarca tanto servicios backend en Rust como componentes frontend en Svelte:

```powershell
# Ejecutar suite de pruebas backend en Rust (Unitarias, Integración y Benchmarks)
cd src-tauri; cargo test; cd ..

# Ejecutar benchmark reproducible de consulta unificada (15x-30x reducción de subprocesos)
cd src-tauri; cargo test --test context_caching_benchmark -- --nocapture; cd ..

# Verificación de tipos en frontend y compilación de producción
npm run check
npm run build
```

**Quality Gates Automatizados en CI:**
- 🛡️ **Repositorios Git Temporales y Desechables**: Repositorios reales generados con `tempfile` que validan escenarios ortogonales de integración: worktrees limpios y sucios, `HEAD` desacoplado, ramas remotas eliminadas, ramas mergeadas, protección de ramas principales, auditoría de commits sin pushear, worktrees bloqueados (`git worktree lock`), rutas largas de Windows y eliminación segura de carpetas.
- ⚡ **Cero Regresiones y Concurrencia Acotada**: 100% de éxito en pruebas automatizadas con límites estrictos de concurrencia (pool Rayon acotado entre repositorios; secuencial dentro de cada repositorio para eliminar bloqueos de `.git/index.lock`).

---

### 6. Documentación y Decisiones Arquitectónicas
- 🧭 [Guía de Interfaz de Usuario y Navegación](docs/ui-guide.md)
- 📖 [Arquitectura Técnica y Diseño](docs/architecture.md)
- 📊 [Benchmark: Reducción de Subprocesos y Consulta Unificada de Contexto](docs/benchmarks/context-caching-benchmark.md)
- 🏛️ [Registro de Decisiones Arquitectónicas (ADRs)](docs/adr/)
  - [ADR 0001: Integración con System Tray y Posicionamiento de Ventana](docs/adr/0001-tauri-v2-system-tray-and-window-positioning.md)
  - [ADR 0002: Flag Win32 de Creación de Subprocesos](docs/adr/0002-windows-subprocess-no-window-flag.md)
  - [ADR 0003: Protocolo Git Porcelain y Guardas de Seguridad](docs/adr/0003-git-porcelain-preflight-safety.md)
  - [ADR 0004: Separación Dual de IDE y Terminal y Endurecimiento de Subprocesos](docs/adr/0004-ide-terminal-separation-and-subprocess-hardening.md)
  - [ADR 0005: Actualizaciones Parciales de Estado y Caché de Contexto por Repositorio](docs/adr/0005-delta-patch-state-and-repo-context-caching.md)
  - [ADR 0006: Guardas de Seguridad del Limpiador de Ramas](docs/adr/0006-branch-cleaner-safety-guards.md)
  - [ADR 0007: Arquitectura de Acciones Rápidas y Limpieza Masiva Atómica](docs/adr/0007-quick-actions-and-atomic-bulk-cleanup.md)
  - [ADR 0008: Consultas Git Unificadas, Configuración Local de GitHub CLI y Suspensión de WebView2](docs/adr/0008-unified-git-queries-local-gh-config-and-webview2-suspension.md)
  - [Contrato Formal: Acciones Rápidas y Limpieza Masiva](docs/contracts/quick-actions-and-bulk-cleanup.contract.md)
- 🤝 [Guía de Contribución](CONTRIBUTING.md)

---

## Licencia

Este proyecto está bajo la Licencia MIT. Consulta el archivo [LICENSE](LICENSE) para más detalles.
