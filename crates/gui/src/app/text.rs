//! Texto traduzido e log de console da casca (`tr`/`tr_repl`/`log`/`say`).
//! Extraído de `app/mod.rs`: responsabilidade única — localização/render.

use super::App;
use fogueira_core::languages::Text;

impl App {
    pub(super) fn log(&mut self, line: impl Into<String>) {
        let line = line.into();
        // Sem roteamento por prefixo de idioma: a severidade do log
        // não pode depender da palavra "erro" no texto traduzido.
        if self.last_console_line.as_deref() == Some(line.as_str()) {
            self.repeat_count += 1;
            if self.repeat_count >= 50 {
                // Linha que fecha o ciclo de repetições: mantém o
                // comportamento anterior (disco + nota no console).
                fogueira_core::logging::info(line.clone());
                let note = self.tr_repl(
                    Text::LogRepeated,
                    &[("count", self.repeat_count.to_string())],
                );
                self.console.push(note.clone());
                self.last_console_line = Some(note);
                self.repeat_count = 0;
                self.trim_console();
                return;
            }
            // Repetição suprimida (< 50): retorna sem tocar o console
            // (como antes) e sem gravar no disco — o arquivo de log
            // não recebe cada repetição colapsada.
            return;
        }
        fogueira_core::logging::info(line.clone());
        self.last_console_line = Some(line.clone());
        self.repeat_count = 0;
        // Sanitiza uma vez na entrada (não por frame na view).
        self.console.push(crate::ui::safe_text(&line));
        self.trim_console();
    }
    /// Define a mensagem de status e grava a mesma linha no console/log.
    pub(super) fn say(&mut self, message: String) {
        self.status = message.clone();
        self.log(message);
    }

    fn trim_console(&mut self) {
        if self.console.len() > 500 {
            let excess = self.console.len() - 500;
            self.console.drain(..excess);
        }
    }

    pub(crate) fn tr(&self, text: Text) -> String {
        fogueira_core::languages::tr(text, &self.texts).to_string()
    }
}
