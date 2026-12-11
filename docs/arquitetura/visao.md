# Visão

**Fogueira** é um launcher de Minecraft escrito em **Rust**, com GUI nativa
leve (sem Electron/webview), voltado para **contas offline** (cracked), com
foco em:

- Gerenciamento de **instâncias** isoladas (versão + loader + mods + mundo).
- **Mods, modpacks, resource packs (texturas) e shaders**: buscar, instalar,
  atualizar, excluir, desativar.
- **Download automático da JVM** mais adequada e **performática** para cada versão.
- Inspiração de UX no **SKLauncher**.

### Objetivos

1. Simples de usar, leve e rápido de abrir.
2. Tudo em Rust; um único binário portátil (GUI iced).
3. Núcleo de domínio testável sem GUI (headless).
4. Baixar apenas arquivos oficiais (Mojang/piston) e de fontes públicas
   (Modrinth). Nunca redistribuir o jogo.

### Não-objetivos (por agora)

- Contas Microsoft/online e Realms (arquitetura deve permitir no futuro).
- Servidores multiplayer próprios.
- Suporte a macOS diferencial (código deve compilar, foco Windows/Linux).
