//! Auto-update check (GitHub Releases) + one-click feedback.
//!
//! Update: GET the latest release of sayyidlan/DroidNest, compare
//! its tag with this build's version, and offer the matching
//! platform asset (or the release page) — never installs silently.
//!
//! Feedback: exports a zip with a sanitized diagnostics summary
//! plus the app/emulator/crash logs (home dir, username and
//! e-mail addresses redacted), copies the summary to the
//! clipboard, and opens a prefilled GitHub issue. Nothing is
//! uploaded automatically; the user attaches the zip themselves.

use crate::i18n::Lang;
use crate::rtl;
use std::io::Write;
use std::path::PathBuf;

pub const REPO: &str = "sayyidlan/DroidNest";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub release_url: String,
    /// Direct download for this OS/arch when the release has one.
    pub asset_url: Option<String>,
    pub asset_name: Option<String>,
}

impl UpdateInfo {
    pub fn open_url(&self) -> &str {
        self.asset_url.as_deref().unwrap_or(&self.release_url)
    }
}

/// Parse "v1.2.3" / "1.2" / "1.2.3-beta" into comparable parts.
pub fn parse_version(s: &str) -> Option<Vec<u64>> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let core = s.split(['-', '+']).next()?;
    if core.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for p in core.split('.') {
        parts.push(p.parse::<u64>().ok()?);
    }
    Some(parts)
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    let (Some(mut a), Some(mut b)) = (parse_version(latest), parse_version(current)) else {
        return false;
    };
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

/// Pick the release asset for this OS/arch from (name, url) pairs.
pub fn pick_asset<'a>(assets: &'a [(String, String)], os: &str, arch: &str) -> Option<&'a (String, String)> {
    let lower: Vec<String> = assets.iter().map(|(n, _)| n.to_lowercase()).collect();
    let find = |pred: &dyn Fn(&str) -> bool| {
        lower.iter().position(|n| pred(n)).map(|i| &assets[i])
    };
    match os {
        "windows" => find(&|n| n.contains("win") && n.ends_with(".zip"))
            .or_else(|| find(&|n| n.ends_with(".exe"))),
        "macos" => {
            let want = if arch == "aarch64" { "arm64" } else { "x86_64" };
            find(&|n| n.contains("macos") && n.contains("universal") && n.ends_with(".zip"))
                .or_else(|| find(&|n| n.contains("macos") && n.contains(want) && n.ends_with(".zip")))
                .or_else(|| find(&|n| n.contains("macos") && n.ends_with(".zip")))
        }
        _ => find(&|n| n.ends_with(".appimage"))
            .or_else(|| find(&|n| n.contains("linux") && n.ends_with(".tar.gz")))
            .or_else(|| find(&|n| n.ends_with(".deb"))),
    }
}

/// Query GitHub for the latest release. Ok(None) = up to date.
pub fn check_latest() -> Result<Option<UpdateInfo>, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let mut resp = crate::download::http_get(
        &url,
        &[
            ("User-Agent", crate::download::USER_AGENT),
            ("Accept", "application/vnd.github+json"),
        ],
    )?;
    if resp.status().as_u16() != 200 {
        return Err(format!("update check HTTP {}", resp.status().as_u16()));
    }
    // API body cap: a release payload is tens of KB.
    let text = resp
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let tag = v
        .get("tag_name")
        .and_then(|t| t.as_str())
        .filter(|t| {
            t.len() <= 64
                && t.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+' | b'v' | b'V'))
        })
        .ok_or_else(|| "no tag_name in release".to_string())?;
    if !is_newer(tag, CURRENT_VERSION) {
        return Ok(None);
    }
    // Server-supplied URLs are opened in the browser: https on
    // github.com only, else fall back to the known releases page.
    let release_url = v
        .get("html_url")
        .and_then(|t| t.as_str())
        .filter(|u| {
            crate::download::validate_https_url(u, Some(&["github.com"])).is_ok()
        })
        .unwrap_or("https://github.com/sayyidlan/DroidNest/releases")
        .to_string();
    let assets: Vec<(String, String)> = v
        .get("assets")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| {
                    Some((
                        a.get("name")?.as_str()?.to_string(),
                        a.get("browser_download_url")?.as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x86_64" };
    // Only offer a direct download whose URL is https on
    // github.com and whose filename is a plain file name;
    // otherwise the release page is offered instead.
    let picked = pick_asset(&assets, crate::platform::os_key(), arch).filter(|(name, url)| {
        crate::download::validate_https_url(url, Some(&["github.com"])).is_ok()
            && !name.is_empty()
            && name.len() <= 255
            && !name.contains(['/', '\\', ':'])
            && !name.ends_with(['.', ' '])
    });
    Ok(Some(UpdateInfo {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        release_url,
        asset_url: picked.map(|(_, u)| u.clone()),
        asset_name: picked.map(|(n, _)| n.clone()),
    }))
}

// ---------- diagnostics / feedback ----------

/// Redact home dir, username and e-mail addresses from log text.
pub fn sanitize(text: &str) -> String {
    let mut out = text.to_string();
    if let Some(home) = crate::platform::home_dir() {
        let h = home.display().to_string();
        if h.len() > 3 {
            out = out.replace(&h, "~");
            out = out.replace(&h.replace('\\', "/"), "~");
        }
    }
    for var in ["USERNAME", "USER"] {
        if let Ok(user) = std::env::var(var) {
            if user.len() > 2 {
                out = out.replace(&user, "<user>");
            }
        }
    }
    // E-mail addresses: token containing '@' with a dot after it.
    let mut result = String::with_capacity(out.len());
    for token in out.split_inclusive(|c: char| c.is_whitespace()) {
        let trimmed = token.trim();
        if trimmed.contains('@')
            && trimmed.rsplit('@').next().map(|d| d.contains('.')).unwrap_or(false)
        {
            let lead = &token[..token.len() - token.trim_start().len()];
            let trail = &token[token.trim_end().len()..];
            result.push_str(lead);
            result.push_str("<email>");
            result.push_str(trail);
        } else {
            result.push_str(token);
        }
    }
    result
}

fn tail(text: &str, max_lines: usize, max_bytes: usize) -> String {
    let start = text.len().saturating_sub(max_bytes);
    let mut s = &text[start..];
    // Don't split a UTF-8 char or start mid-line.
    while !s.is_empty() && !text.is_char_boundary(text.len() - s.len()) {
        s = &s[1..];
    }
    let lines: Vec<&str> = s.lines().collect();
    if lines.len() > max_lines {
        lines[lines.len() - max_lines..].join("\n")
    } else {
        s.to_string()
    }
}

/// Non-personal diagnostics summary (no paths with usernames,
/// no account data): version, OS, settings shape, runtime shape.
pub fn diagnostics(settings: &crate::settings::Settings, runtime: Option<&crate::runtime::Runtime>, status: &str) -> String {
    let (w, h, dpi) = settings.screen();
    let runtime_line = match runtime {
        Some(rt) => format!("android-{}/{}/{}", rt.image.api, rt.image.tag, rt.image.abi),
        None => "not found".to_string(),
    };
    sanitize(&format!(
        "DroidNest {CURRENT_VERSION}\n\
         OS: {} / {}\n\
         Language: {}\n\
         Status: {status}\n\
         Runtime: {runtime_line}\n\
         GPU: {}  Vulkan: {}  Quality: {}\n\
         Resolution: {w}x{h} @{dpi}dpi  Memory: {} MB  Cores: {}\n\
         Play Store: {}  Magisk: {}  Lawnchair: {}\n\
         Camera mode: {}  Mic: {}  Audio out: {}  Shared folder: {}\n",
        crate::platform::os_key(),
        crate::platform::host_abi(),
        settings.language,
        settings.gpu,
        settings.vulkan,
        settings.render_quality,
        settings.memory_mb,
        settings.cores,
        settings.play_store,
        settings.magisk,
        settings.install_lawnchair,
        settings.camera_mode,
        settings.mic_input,
        settings.audio_output,
        settings.shared_folder,
    ))
}

/// Sanitized tails of the log files, newest sources first.
/// Shared by the feedback zip and the auto-written issue draft.
pub fn collect_logs(max_lines: usize, max_bytes: usize) -> Vec<(String, String)> {
    let data = crate::settings::data_dir();
    let mut out = Vec::new();
    for name in ["crash.log", "droidnest.log", "emulator.log", "droidnest.log.1"] {
        // Bounded tail read: never load a whole (possibly huge)
        // log file just to keep its last lines.
        let text = (|| -> Option<String> {
            use std::io::{Read, Seek, SeekFrom};
            let path = data.join(name);
            let len = std::fs::metadata(&path).ok()?.len();
            let want = (max_bytes as u64).clamp(1, 1024 * 1024).min(len);
            let mut f = std::fs::File::open(&path).ok()?;
            f.seek(SeekFrom::Start(len - want)).ok()?;
            let mut buf = Vec::with_capacity(want as usize);
            f.take(want).read_to_end(&mut buf).ok()?;
            Some(String::from_utf8_lossy(&buf).into_owned())
        })();
        if let Some(text) = text {
            if !text.trim().is_empty() {
                out.push((name.to_string(), sanitize(&tail(&text, max_lines, max_bytes))));
            }
        }
    }
    out
}

/// Write the feedback zip (diagnostics + auto-written issue
/// draft + sanitized logs) into `<data_dir>/feedback/`.
pub fn export_feedback_zip(diag: &str, issue_body: &str) -> Result<PathBuf, String> {
    let dir = crate::settings::data_dir().join("feedback");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = crate::platform::local_clock().replace([':', ' '], "-");
    let path = dir.join(format!("droidnest-feedback-{stamp}.zip"));
    let file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut add = |name: &str, content: &str| -> Result<(), String> {
        zip.start_file(name, opts).map_err(|e| e.to_string())?;
        zip.write_all(content.as_bytes()).map_err(|e| e.to_string())?;
        Ok(())
    };
    add("diagnostics.txt", diag)?;
    add("issue.md", issue_body)?;
    for (name, text) in collect_logs(400, 256 * 1024) {
        add(&name, &text)?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

// ---------- auto-written issue draft ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ErrorKind {
    Crash,
    Boot,
    Download,
    Generic,
}

pub struct IssueDraft {
    pub title: String,
    pub body: String,
    pub url: String,
}

const ERROR_WORDS: &[&str] = &[
    "panic", "fatal", "error", "failed", "failure", "exception", "crash",
    "timed out", "timeout", "permission denied", "access denied", "refused",
    "not found", "no such", "unable", "could not", "cannot", "invalid",
    "missing", "exited with", "segfault", "abort",
    // Log lines follow the UI language; cover the common ones.
    "失败", "错误", "无法", "超时", "崩溃", "找不到", "拒绝",
    "fehler", "fehlgeschlagen", "erreur", "échec", "ошибка", "сбой",
];

fn is_error_line(line: &str) -> bool {
    let l = line.to_lowercase();
    if l.contains("no error") || l.contains("0 errors") || l.contains("error: 0") {
        return false;
    }
    ERROR_WORDS.iter().any(|w| l.contains(w))
}

/// Strip a leading "[timestamp]" and cap the length.
fn clean_line(line: &str, max_chars: usize) -> String {
    let mut s = line.trim();
    if s.starts_with('[') {
        if let Some(end) = s.find("] ") {
            s = &s[end + 2..];
        }
    }
    let s: String = s.chars().filter(|c| *c != '`').collect();
    if s.chars().count() > max_chars {
        format!("{}…", s.chars().take(max_chars).collect::<String>().trim_end())
    } else {
        s
    }
}

struct ErrorSummary {
    kind: ErrorKind,
    headline: String,
    excerpt: String,
}

/// Find the most recent error across the logs (crash first) and
/// keep a few lines of context around it.
fn summarize(logs: &[(String, String)]) -> Option<ErrorSummary> {
    for (name, text) in logs {
        let lines: Vec<&str> = text.lines().collect();
        let Some(idx) = lines.iter().rposition(|l| is_error_line(l)) else {
            continue;
        };
        let headline = clean_line(lines[idx], 140);
        let lo = idx.saturating_sub(4);
        let hi = (idx + 3).min(lines.len());
        let mut excerpt = lines[lo..hi]
            .iter()
            .map(|l| clean_line(l, 300))
            .collect::<Vec<_>>()
            .join("\n");
        if excerpt.chars().count() > 1600 {
            excerpt = excerpt.chars().rev().take(1600).collect::<String>()
                .chars().rev().collect();
        }
        let h = headline.to_lowercase();
        let kind = if name == "crash.log" || h.contains("panic") || h.contains("crash")
            || h.contains("崩溃") || h.contains("segfault")
        {
            ErrorKind::Crash
        } else if ["download", "network", "timed out", "timeout", "connection",
                   "下载", "网络", "超时"].iter().any(|w| h.contains(w))
        {
            ErrorKind::Download
        } else if name == "emulator.log"
            || ["emulator", "boot", "adb", "avd", "模拟器", "启动"]
                .iter().any(|w| h.contains(w))
        {
            ErrorKind::Boot
        } else {
            ErrorKind::Generic
        };
        return Some(ErrorSummary { kind, headline, excerpt });
    }
    None
}

struct IssueStrings {
    summary: &'static str,
    happened: &'static str,
    steps: &'static str,
    steps_body: &'static str,
    expected: &'static str,
    actual: &'static str,
    diagnostics: &'static str,
    auto_note: &'static str,
    no_error: &'static str,
    exp_crash: &'static str,
    exp_boot: &'static str,
    exp_download: &'static str,
    exp_generic: &'static str,
    attach: &'static str,
}

fn issue_strings(lang: Lang) -> IssueStrings {
    match lang {
        Lang::Zh => IssueStrings {
            summary: "概要", happened: "发生了什么（根据日志自动填写）",
            steps: "复现步骤",
            steps_body: "1. 打开 DroidNest\n2. <!-- 如果记得，补一句你点了什么 -->",
            expected: "期望结果", actual: "实际结果", diagnostics: "诊断信息",
            auto_note: "这份描述由 DroidNest 根据日志自动生成，提交前请检查一遍。",
            no_error: "日志里没有找到明确的错误（状态：{status}）。",
            exp_crash: "DroidNest 不崩溃，能正常使用。",
            exp_boot: "安卓正常开机并进入桌面。",
            exp_download: "下载顺利完成。",
            exp_generic: "操作顺利完成，不出现错误。",
            attach: "请把导出的 droidnest-feedback-*.zip 附到这个 issue 里（设置 → 反馈）。",
        },
        Lang::De => IssueStrings {
            summary: "Zusammenfassung", happened: "Was passiert ist (automatisch aus dem Log)",
            steps: "Schritte zum Reproduzieren",
            steps_body: "1. DroidNest öffnen\n2. <!-- Falls du dich erinnerst: was hast du angeklickt? -->",
            expected: "Erwartetes Verhalten", actual: "Tatsächliches Verhalten",
            diagnostics: "Diagnose",
            auto_note: "Diese Beschreibung wurde von DroidNest automatisch aus dem Log erstellt. Bitte vor dem Absenden prüfen.",
            no_error: "Im Log wurde kein klarer Fehler gefunden (Status: {status}).",
            exp_crash: "DroidNest stürzt nicht ab und lässt sich normal nutzen.",
            exp_boot: "Android startet normal bis zum Startbildschirm.",
            exp_download: "Der Download läuft erfolgreich durch.",
            exp_generic: "Die Aktion läuft ohne Fehler durch.",
            attach: "Bitte die exportierte droidnest-feedback-*.zip an dieses Issue anhängen (Einstellungen → Feedback).",
        },
        Lang::Es => IssueStrings {
            summary: "Resumen", happened: "Qué pasó (automático, desde el registro)",
            steps: "Pasos para reproducirlo",
            steps_body: "1. Abrir DroidNest\n2. <!-- Si lo recuerdas, añade qué pulsaste -->",
            expected: "Resultado esperado", actual: "Resultado real",
            diagnostics: "Diagnóstico",
            auto_note: "DroidNest escribió esta descripción automáticamente desde el registro. Revísala antes de enviar.",
            no_error: "No se encontró un error claro en el registro (estado: {status}).",
            exp_crash: "DroidNest no se cierra y se puede usar con normalidad.",
            exp_boot: "Android arranca con normalidad hasta la pantalla de inicio.",
            exp_download: "La descarga termina correctamente.",
            exp_generic: "La acción termina sin errores.",
            attach: "Adjunta el droidnest-feedback-*.zip exportado a este issue (Ajustes → Comentarios).",
        },
        Lang::Fr => IssueStrings {
            summary: "Résumé", happened: "Ce qui s'est passé (automatique, d'après le journal)",
            steps: "Étapes pour reproduire",
            steps_body: "1. Ouvrir DroidNest\n2. <!-- Si vous vous en souvenez, ajoutez ce que vous avez cliqué -->",
            expected: "Résultat attendu", actual: "Résultat réel",
            diagnostics: "Diagnostic",
            auto_note: "DroidNest a rédigé cette description automatiquement à partir du journal. Vérifiez-la avant d'envoyer.",
            no_error: "Aucune erreur claire dans le journal (état : {status}).",
            exp_crash: "DroidNest ne plante pas et reste utilisable.",
            exp_boot: "Android démarre normalement jusqu'à l'écran d'accueil.",
            exp_download: "Le téléchargement se termine correctement.",
            exp_generic: "L'action se termine sans erreur.",
            attach: "Joignez le droidnest-feedback-*.zip exporté à cette issue (Réglages → Retour).",
        },
        Lang::Pt => IssueStrings {
            summary: "Resumo", happened: "O que aconteceu (automático, a partir do log)",
            steps: "Passos para reproduzir",
            steps_body: "1. Abrir o DroidNest\n2. <!-- Se lembrar, acrescente o que você clicou -->",
            expected: "Resultado esperado", actual: "Resultado real",
            diagnostics: "Diagnóstico",
            auto_note: "O DroidNest escreveu esta descrição automaticamente a partir do log. Confira antes de enviar.",
            no_error: "Nenhum erro claro no log (status: {status}).",
            exp_crash: "O DroidNest não trava e pode ser usado normalmente.",
            exp_boot: "O Android inicia normalmente até a tela inicial.",
            exp_download: "O download termina com sucesso.",
            exp_generic: "A ação termina sem erros.",
            attach: "Anexe o droidnest-feedback-*.zip exportado a esta issue (Configurações → Feedback).",
        },
        Lang::Ru => IssueStrings {
            summary: "Кратко", happened: "Что произошло (автоматически, из лога)",
            steps: "Шаги для воспроизведения",
            steps_body: "1. Открыть DroidNest\n2. <!-- Если помните, добавьте, что нажимали -->",
            expected: "Ожидаемый результат", actual: "Фактический результат",
            diagnostics: "Диагностика",
            auto_note: "DroidNest составил это описание автоматически по логу. Проверьте перед отправкой.",
            no_error: "Явной ошибки в логе не найдено (статус: {status}).",
            exp_crash: "DroidNest не падает и работает нормально.",
            exp_boot: "Android нормально загружается до главного экрана.",
            exp_download: "Загрузка завершается успешно.",
            exp_generic: "Действие завершается без ошибок.",
            attach: "Прикрепите экспортированный droidnest-feedback-*.zip к этому issue (Настройки → Обратная связь).",
        },
        Lang::It => IssueStrings {
            summary: "Riepilogo", happened: "Cosa è successo (automatico, dal log)",
            steps: "Passaggi per riprodurre",
            steps_body: "1. Apri DroidNest\n2. <!-- Se lo ricordi, aggiungi cosa hai cliccato -->",
            expected: "Risultato atteso", actual: "Risultato effettivo",
            diagnostics: "Diagnostica",
            auto_note: "DroidNest ha scritto questa descrizione automaticamente dal log. Controllala prima di inviare.",
            no_error: "Nessun errore chiaro nel log (stato: {status}).",
            exp_crash: "DroidNest non si chiude e si usa normalmente.",
            exp_boot: "Android si avvia normalmente fino alla schermata home.",
            exp_download: "Il download si completa correttamente.",
            exp_generic: "L'azione si completa senza errori.",
            attach: "Allega il droidnest-feedback-*.zip esportato a questa issue (Impostazioni → Feedback).",
        },
        Lang::Ug => IssueStrings {
            summary: "قىسقىچە", happened: "نېمە بولدى (خاتىرىدىن ئاپتوماتىك)",
            steps: "قايتا كۆرۈش قەدەملىرى",
            steps_body: "1. DroidNest نى ئېچىش\n2. <!-- ئېسىڭىزدە بولسا، نېمىنى باسقىنىڭىزنى قوشۇڭ -->",
            expected: "كۈتۈلگەن نەتىجە", actual: "ئەمەلىي نەتىجە",
            diagnostics: "دىئاگنوز",
            auto_note: "بۇ چۈشەندۈرۈشنى DroidNest خاتىرىدىن ئاپتوماتىك يازدى. يوللاشتىن بۇرۇن تەكشۈرۈڭ.",
            no_error: "خاتىرىدە ئېنىق خاتالىق تېپىلمىدى (ھالەت: {status}).",
            exp_crash: "DroidNest چۈشۈپ كەتمەي نورمال ئىشلىتىلىدۇ.",
            exp_boot: "Android نورمال قوزغىلىپ باش ئېكرانغا كىرىدۇ.",
            exp_download: "چۈشۈرۈش مۇۋەپپەقىيەتلىك تاماملىنىدۇ.",
            exp_generic: "مەشغۇلات خاتالىقسىز تاماملىنىدۇ.",
            attach: "چىقىرىلغان droidnest-feedback-*.zip نى بۇ issue غا قوشۇڭ (تەڭشەك → پىكىر).",
        },
        Lang::Bn => IssueStrings {
            summary: "সারাংশ", happened: "কী ঘটেছে (লগ থেকে স্বয়ংক্রিয়)",
            steps: "পুনরায় ঘটানোর ধাপ",
            steps_body: "1. DroidNest খুলুন\n2. <!-- মনে থাকলে, কী ক্লিক করেছিলেন যোগ করুন -->",
            expected: "প্রত্যাশিত ফলাফল", actual: "প্রকৃত ফলাফল",
            diagnostics: "ডায়াগনস্টিক",
            auto_note: "DroidNest লগ থেকে এই বিবরণ স্বয়ংক্রিয়ভাবে লিখেছে। পাঠানোর আগে দেখে নিন।",
            no_error: "লগে স্পষ্ট কোনো ত্রুটি পাওয়া যায়নি (অবস্থা: {status})।",
            exp_crash: "DroidNest ক্র্যাশ না করে স্বাভাবিকভাবে চলে।",
            exp_boot: "Android স্বাভাবিকভাবে হোম স্ক্রিন পর্যন্ত চালু হয়।",
            exp_download: "ডাউনলোড সফলভাবে শেষ হয়।",
            exp_generic: "কাজটি ত্রুটি ছাড়াই শেষ হয়।",
            attach: "রপ্তানি করা droidnest-feedback-*.zip এই issue-তে সংযুক্ত করুন (সেটিংস → মতামত)।",
        },
        Lang::Hi => IssueStrings {
            summary: "सारांश", happened: "क्या हुआ (लॉग से स्वचालित)",
            steps: "दोहराने के चरण",
            steps_body: "1. DroidNest खोलें\n2. <!-- याद हो तो जोड़ें कि आपने क्या क्लिक किया था -->",
            expected: "अपेक्षित परिणाम", actual: "वास्तविक परिणाम",
            diagnostics: "डायग्नोस्टिक्स",
            auto_note: "DroidNest ने यह विवरण लॉग से अपने आप लिखा है। भेजने से पहले जाँच लें।",
            no_error: "लॉग में कोई स्पष्ट त्रुटि नहीं मिली (स्थिति: {status})।",
            exp_crash: "DroidNest क्रैश न हो और सामान्य रूप से चले।",
            exp_boot: "Android सामान्य रूप से होम स्क्रीन तक चालू हो।",
            exp_download: "डाउनलोड सफलतापूर्वक पूरा हो।",
            exp_generic: "कार्य बिना त्रुटि के पूरा हो।",
            attach: "निर्यात किया गया droidnest-feedback-*.zip इस issue में संलग्न करें (सेटिंग्स → प्रतिक्रिया)।",
        },
        Lang::Ms => IssueStrings {
            summary: "Ringkasan", happened: "Apa yang berlaku (automatik, dari log)",
            steps: "Langkah untuk ulang semula",
            steps_body: "1. Buka DroidNest\n2. <!-- Jika ingat, tambah apa yang anda klik -->",
            expected: "Hasil yang dijangka", actual: "Hasil sebenar",
            diagnostics: "Diagnostik",
            auto_note: "DroidNest menulis penerangan ini secara automatik dari log. Semak sebelum hantar.",
            no_error: "Tiada ralat yang jelas dalam log (status: {status}).",
            exp_crash: "DroidNest tidak ranap dan boleh digunakan seperti biasa.",
            exp_boot: "Android bermula seperti biasa hingga skrin utama.",
            exp_download: "Muat turun selesai dengan jayanya.",
            exp_generic: "Tindakan selesai tanpa ralat.",
            attach: "Lampirkan droidnest-feedback-*.zip yang dieksport pada issue ini (Tetapan → Maklum balas).",
        },
        Lang::Kk => IssueStrings {
            summary: "Қысқаша", happened: "Не болды (логтан автоматты)",
            steps: "Қайталау қадамдары",
            steps_body: "1. DroidNest ашу\n2. <!-- Есіңізде болса, нені басқаныңызды қосыңыз -->",
            expected: "Күтілетін нәтиже", actual: "Нақты нәтиже",
            diagnostics: "Диагностика",
            auto_note: "Бұл сипаттаманы DroidNest логтан автоматты жазды. Жібермес бұрын тексеріңіз.",
            no_error: "Логта анық қате табылмады (күйі: {status}).",
            exp_crash: "DroidNest құламай, қалыпты жұмыс істейді.",
            exp_boot: "Android қалыпты жүктеліп, басты экранға шығады.",
            exp_download: "Жүктеу сәтті аяқталады.",
            exp_generic: "Әрекет қатесіз аяқталады.",
            attach: "Экспортталған droidnest-feedback-*.zip файлын осы issue-ға тіркеңіз (Параметрлер → Кері байланыс).",
        },
        Lang::KkArab => IssueStrings {
            summary: "قىسقاشا", happened: "نە بولدى (لوگتان اۆتوماتتى)",
            steps: "قايتالاۋ قادامدارى",
            steps_body: "1. DroidNest اشۋ\n2. <!-- ەسىڭىزدە بولسا، نەنى باسقانىڭىزدى قوسىڭىز -->",
            expected: "كۇتىلەتىن ناتيجە", actual: "ناقتى ناتيجە",
            diagnostics: "ديياگنوستيكا",
            auto_note: "بۇل سيپاتتامانى DroidNest لوگتان اۆتوماتتى جازدى. جىبەرمەس بۇرىن تەكسەرىڭىز.",
            no_error: "لوگتا انىق قاتە تابىلمادى (كۇيى: {status}).",
            exp_crash: "DroidNest قۇلاماي، قالىپتى جۇمىس ىستەيدى.",
            exp_boot: "Android قالىپتى جۇكتەلىپ، باستى ەكرانعا شىعادى.",
            exp_download: "جۇكتەۋ ساتتى اياقتالادى.",
            exp_generic: "ارەكەت قاتەسىز اياقتالادى.",
            attach: "ەكسپورتتالعان droidnest-feedback-*.zip فايلىن وسى issue-عا تىركەڭىز (پارامەترلەر → كەرى بايلانىس).",
        },
        Lang::Ar => IssueStrings {
            summary: "الملخص", happened: "ما حدث (تلقائيًا من السجل)",
            steps: "خطوات إعادة الإنتاج",
            steps_body: "1. افتح DroidNest\n2. <!-- إن كنت تتذكر، أضف ما نقرت عليه -->",
            expected: "النتيجة المتوقعة", actual: "النتيجة الفعلية",
            diagnostics: "التشخيص",
            auto_note: "كتب DroidNest هذا الوصف تلقائيًا من السجل. راجعه قبل الإرسال.",
            no_error: "لم يتم العثور على خطأ واضح في السجل (الحالة: {status}).",
            exp_crash: "لا يتعطل DroidNest ويعمل بشكل طبيعي.",
            exp_boot: "يبدأ Android بشكل طبيعي حتى الشاشة الرئيسية.",
            exp_download: "يكتمل التنزيل بنجاح.",
            exp_generic: "يكتمل الإجراء دون أخطاء.",
            attach: "أرفق ملف droidnest-feedback-*.zip المصدَّر بهذه الـ issue (الإعدادات ← ملاحظات).",
        },
        Lang::Az => IssueStrings {
            summary: "Xülasə", happened: "Nə baş verdi (jurnaldan avtomatik doldurulub)",
            steps: "Təkrarlama addımları",
            steps_body: "1. DroidNest-i açın\n2. <!-- Xatırlayırsınızsa, kliklədiyiniz hərəkəti əlavə edin -->",
            expected: "Gözlənilən", actual: "Faktiki", diagnostics: "Diaqnostika",
            auto_note: "Bu təsviri DroidNest jurnaldan avtomatik yazdı. Göndərməzdən əvvəl yoxlayın.",
            no_error: "Jurnalda aydın xəta tapılmadı (vəziyyət: {status}).",
            exp_crash: "DroidNest çökmür və istifadə oluna bilən qalır.",
            exp_boot: "Android normal şəkildə ana ekrana açılır.",
            exp_download: "Yükləmə uğurla tamamlanır.",
            exp_generic: "Hərəkət xətasız tamamlanır.",
            attach: "Zəhmət olmasa ixrac edilmiş droidnest-feedback-*.zip faylını əlavə edin (Parametrlər → Rəy).",
        },
        Lang::En => IssueStrings {
            summary: "Summary", happened: "What happened (auto-filled from the log)",
            steps: "Steps to reproduce",
            steps_body: "1. Open DroidNest\n2. <!-- Add the one click/action here if you remember it -->",
            expected: "Expected", actual: "Actual", diagnostics: "Diagnostics",
            auto_note: "DroidNest wrote this description automatically from the log. Please review it before submitting.",
            no_error: "No clear error found in the log (status: {status}).",
            exp_crash: "DroidNest does not crash and stays usable.",
            exp_boot: "Android boots normally to the home screen.",
            exp_download: "The download completes successfully.",
            exp_generic: "The action completes without an error.",
            attach: "Please attach the exported droidnest-feedback-*.zip (Settings → Feedback).",
        },
    }
}

/// Build the full issue draft from the current logs: title,
/// summary, what happened, expected/actual and diagnostics are
/// written automatically; the user only reviews and submits
/// (steps keep one minimal placeholder).
pub fn issue_draft(diag: &str, status: &str, lang: Lang) -> IssueDraft {
    let logs = collect_logs(200, 128 * 1024);
    draft_from_logs(diag, status, lang, &logs)
}

fn draft_from_logs(diag: &str, status: &str, lang: Lang, logs: &[(String, String)]) -> IssueDraft {
    let t = issue_strings(lang);
    let os = crate::platform::os_key();
    let summary = summarize(logs);
    let (title, summary_line, happened, expected, actual) = match &summary {
        Some(s) => {
            let expected = match s.kind {
                ErrorKind::Crash => t.exp_crash,
                ErrorKind::Boot => t.exp_boot,
                ErrorKind::Download => t.exp_download,
                ErrorKind::Generic => t.exp_generic,
            };
            (
                format!("[Bug] {}", clean_line(&s.headline, 80)),
                format!("DroidNest {CURRENT_VERSION} on {os} — {}", s.headline),
                format!("```\n{}\n```", s.excerpt),
                expected.to_string(),
                s.headline.clone(),
            )
        }
        None => (
            format!("[Feedback] DroidNest {CURRENT_VERSION} on {os}"),
            t.no_error.replace("{status}", status),
            t.no_error.replace("{status}", status),
            t.exp_generic.to_string(),
            t.no_error.replace("{status}", status),
        ),
    };
    let build = |excerpt_cap: usize| {
        let happened = if happened.chars().count() > excerpt_cap {
            format!("```\n{}…\n```", happened.chars().take(excerpt_cap).collect::<String>())
        } else {
            happened.clone()
        };
        format!(
            "## {}\n{summary_line}\n\n## {}\n{happened}\n\n## {}\n{}\n\n## {}\n{expected}\n\n## {}\n{actual}\n\n## {}\n```\n{diag}```\n{}\n\n_{}_\n",
            t.summary, t.happened, t.steps, t.steps_body, t.expected,
            t.actual, t.diagnostics, t.attach, t.auto_note,
        )
    };
    // GitHub prefill URLs have a practical length limit; trim
    // the log excerpt (full logs are in the zip) until it fits.
    let mut body = build(usize::MAX);
    for cap in [900, 400, 120] {
        if percent_encode(&body).len() <= 6500 {
            break;
        }
        body = build(cap);
    }
    let url = format!(
        "https://github.com/{REPO}/issues/new?title={}&body={}",
        percent_encode(&title),
        percent_encode(&body)
    );
    IssueDraft { title, body, url }
}

/// Panic hook: append the crash to `<data_dir>/crash.log` so the
/// next feedback export includes it. Keeps the default output too.
pub fn install_crash_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let dir = crate::settings::data_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("crash.log"))
        {
            let _ = writeln!(
                f,
                "[{}] panic: {info}\n{}",
                crate::platform::local_clock(),
                std::backtrace::Backtrace::force_capture()
            );
        }
        default(info);
    }));
}

// ---------- localized strings (16 languages) ----------

pub struct SupportStrings {
    pub auto_update: String,
    pub auto_update_desc: String,
    pub check_update: String,
    pub checking: String,
    pub up_to_date: String,
    pub update_available: String, // {version}
    pub download_update: String,
    pub dismiss: String,
    pub update_failed: String, // {error}
    pub feedback: String,
    pub feedback_desc: String,
    pub feedback_btn: String,
    pub copy_diag: String,
    pub copied: String,
    pub feedback_saved: String, // {path}
    pub feedback_failed: String, // {error}
}

struct Raw {
    auto_update: &'static str,
    auto_update_desc: &'static str,
    check_update: &'static str,
    checking: &'static str,
    up_to_date: &'static str,
    update_available: &'static str,
    download_update: &'static str,
    dismiss: &'static str,
    update_failed: &'static str,
    feedback: &'static str,
    feedback_desc: &'static str,
    feedback_btn: &'static str,
    copy_diag: &'static str,
    copied: &'static str,
    feedback_saved: &'static str,
    feedback_failed: &'static str,
}

pub fn strings(lang: Lang) -> SupportStrings {
    let r = raw(lang);
    let rtl = lang.rtl();
    let v = |s: &str| rtl::visual(s, rtl);
    SupportStrings {
        auto_update: v(r.auto_update),
        auto_update_desc: v(r.auto_update_desc),
        check_update: v(r.check_update),
        checking: v(r.checking),
        up_to_date: v(r.up_to_date),
        update_available: v(r.update_available),
        download_update: v(r.download_update),
        dismiss: v(r.dismiss),
        update_failed: v(r.update_failed),
        feedback: v(r.feedback),
        feedback_desc: v(r.feedback_desc),
        feedback_btn: v(r.feedback_btn),
        copy_diag: v(r.copy_diag),
        copied: v(r.copied),
        feedback_saved: v(r.feedback_saved),
        feedback_failed: v(r.feedback_failed),
    }
}

fn raw(lang: Lang) -> Raw {
    match lang {
        Lang::En => Raw {
            auto_update: "Check for updates",
            auto_update_desc: "Check GitHub Releases on startup. Nothing installs by itself.",
            check_update: "Check now",
            checking: "Checking…",
            up_to_date: "You are up to date.",
            update_available: "DroidNest {version} is available.",
            download_update: "Download",
            dismiss: "Later",
            update_failed: "Update check failed: {error}",
            feedback: "Feedback / report a problem",
            feedback_desc: "Exports a log zip and opens a prefilled GitHub issue. Logs are cleaned of usernames and e-mail addresses; nothing is uploaded automatically. The description is written for you from the log — just review and submit.",
            feedback_btn: "Export logs & open issue",
            copy_diag: "Copy diagnostics",
            copied: "Diagnostics copied.",
            feedback_saved: "Saved {path} — attach it to the issue.",
            feedback_failed: "Feedback export failed: {error}",
        },
        Lang::Zh => Raw {
            auto_update: "检查更新",
            auto_update_desc: "启动时检查 GitHub Releases，不会自动安装。",
            check_update: "立即检查",
            checking: "检查中…",
            up_to_date: "已是最新版本。",
            update_available: "DroidNest {version} 已发布。",
            download_update: "下载",
            dismiss: "稍后",
            update_failed: "检查更新失败：{error}",
            feedback: "反馈 / 报告问题",
            feedback_desc: "导出日志压缩包并打开预填好的 GitHub issue。日志会去掉用户名和邮箱，不会自动上传任何东西。 描述会根据日志自动写好，检查一遍提交就行。",
            feedback_btn: "导出日志并打开 issue",
            copy_diag: "复制诊断信息",
            copied: "诊断信息已复制。",
            feedback_saved: "已保存 {path}，请把它附到 issue 里。",
            feedback_failed: "导出反馈失败：{error}",
        },
        Lang::De => Raw {
            auto_update: "Nach Updates suchen",
            auto_update_desc: "Beim Start GitHub Releases prüfen. Es installiert sich nichts von selbst.",
            check_update: "Jetzt prüfen",
            checking: "Prüfe…",
            up_to_date: "Du bist auf dem neuesten Stand.",
            update_available: "DroidNest {version} ist verfügbar.",
            download_update: "Herunterladen",
            dismiss: "Später",
            update_failed: "Update-Prüfung fehlgeschlagen: {error}",
            feedback: "Feedback / Problem melden",
            feedback_desc: "Exportiert ein Log-Zip und öffnet ein vorausgefülltes GitHub-Issue. Logs werden von Benutzernamen und E-Mails bereinigt; nichts wird automatisch hochgeladen. Die Beschreibung wird aus dem Log für dich geschrieben — nur prüfen und absenden.",
            feedback_btn: "Logs exportieren & Issue öffnen",
            copy_diag: "Diagnose kopieren",
            copied: "Diagnose kopiert.",
            feedback_saved: "Gespeichert: {path} — bitte ans Issue anhängen.",
            feedback_failed: "Feedback-Export fehlgeschlagen: {error}",
        },
        Lang::Es => Raw {
            auto_update: "Buscar actualizaciones",
            auto_update_desc: "Comprueba GitHub Releases al iniciar. Nada se instala solo.",
            check_update: "Comprobar ahora",
            checking: "Comprobando…",
            up_to_date: "Ya tienes la última versión.",
            update_available: "DroidNest {version} está disponible.",
            download_update: "Descargar",
            dismiss: "Más tarde",
            update_failed: "La comprobación falló: {error}",
            feedback: "Comentarios / informar de un problema",
            feedback_desc: "Exporta un zip con registros y abre un issue de GitHub prellenado. Los registros se limpian de nombres de usuario y correos; nada se sube automáticamente. La descripción se escribe sola desde el registro: solo revísala y envíala.",
            feedback_btn: "Exportar registros y abrir issue",
            copy_diag: "Copiar diagnóstico",
            copied: "Diagnóstico copiado.",
            feedback_saved: "Guardado en {path}: adjúntalo al issue.",
            feedback_failed: "La exportación falló: {error}",
        },
        Lang::Fr => Raw {
            auto_update: "Rechercher des mises à jour",
            auto_update_desc: "Vérifie GitHub Releases au démarrage. Rien ne s'installe tout seul.",
            check_update: "Vérifier",
            checking: "Vérification…",
            up_to_date: "Vous êtes à jour.",
            update_available: "DroidNest {version} est disponible.",
            download_update: "Télécharger",
            dismiss: "Plus tard",
            update_failed: "Échec de la vérification : {error}",
            feedback: "Retour / signaler un problème",
            feedback_desc: "Exporte un zip de journaux et ouvre une issue GitHub préremplie. Les journaux sont nettoyés des noms d'utilisateur et e-mails ; rien n'est envoyé automatiquement. La description est rédigée pour vous à partir du journal : relisez et envoyez.",
            feedback_btn: "Exporter les journaux et ouvrir l'issue",
            copy_diag: "Copier le diagnostic",
            copied: "Diagnostic copié.",
            feedback_saved: "Enregistré : {path} — joignez-le à l'issue.",
            feedback_failed: "Échec de l'export : {error}",
        },
        Lang::Pt => Raw {
            auto_update: "Procurar atualizações",
            auto_update_desc: "Verifica o GitHub Releases ao iniciar. Nada é instalado sozinho.",
            check_update: "Verificar agora",
            checking: "Verificando…",
            up_to_date: "Você está atualizado.",
            update_available: "DroidNest {version} está disponível.",
            download_update: "Baixar",
            dismiss: "Depois",
            update_failed: "A verificação falhou: {error}",
            feedback: "Feedback / relatar um problema",
            feedback_desc: "Exporta um zip de logs e abre uma issue do GitHub pré-preenchida. Os logs são limpos de nomes de usuário e e-mails; nada é enviado automaticamente. A descrição é escrita para você a partir do log — é só conferir e enviar.",
            feedback_btn: "Exportar logs e abrir issue",
            copy_diag: "Copiar diagnóstico",
            copied: "Diagnóstico copiado.",
            feedback_saved: "Salvo em {path} — anexe à issue.",
            feedback_failed: "A exportação falhou: {error}",
        },
        Lang::Ru => Raw {
            auto_update: "Проверять обновления",
            auto_update_desc: "Проверять GitHub Releases при запуске. Само ничего не устанавливается.",
            check_update: "Проверить",
            checking: "Проверка…",
            up_to_date: "У вас последняя версия.",
            update_available: "Доступна версия DroidNest {version}.",
            download_update: "Скачать",
            dismiss: "Позже",
            update_failed: "Проверка обновлений не удалась: {error}",
            feedback: "Обратная связь / сообщить о проблеме",
            feedback_desc: "Экспортирует zip с логами и открывает заполненный GitHub issue. Из логов удаляются имена пользователей и адреса почты; ничего не загружается автоматически. Описание составится само по логу — просто проверьте и отправьте.",
            feedback_btn: "Экспорт логов и открыть issue",
            copy_diag: "Копировать диагностику",
            copied: "Диагностика скопирована.",
            feedback_saved: "Сохранено: {path} — прикрепите к issue.",
            feedback_failed: "Экспорт не удался: {error}",
        },
        Lang::It => Raw {
            auto_update: "Controlla aggiornamenti",
            auto_update_desc: "Controlla GitHub Releases all'avvio. Niente si installa da solo.",
            check_update: "Controlla ora",
            checking: "Controllo…",
            up_to_date: "Sei aggiornato.",
            update_available: "DroidNest {version} è disponibile.",
            download_update: "Scarica",
            dismiss: "Più tardi",
            update_failed: "Controllo aggiornamenti fallito: {error}",
            feedback: "Feedback / segnala un problema",
            feedback_desc: "Esporta uno zip dei log e apre una issue GitHub precompilata. I log sono ripuliti da nomi utente ed e-mail; nulla viene caricato automaticamente. La descrizione viene scritta per te dal log: controllala e invia.",
            feedback_btn: "Esporta log e apri issue",
            copy_diag: "Copia diagnostica",
            copied: "Diagnostica copiata.",
            feedback_saved: "Salvato in {path}: allegalo alla issue.",
            feedback_failed: "Esportazione fallita: {error}",
        },
        Lang::Ug => Raw {
            auto_update: "يېڭىلاشنى تەكشۈرۈش",
            auto_update_desc: "قوزغالغاندا GitHub Releases نى تەكشۈرىدۇ. ھېچنېمە ئۆزلۈكىدىن ئورنىتىلمايدۇ.",
            check_update: "ھازىر تەكشۈرۈش",
            checking: "تەكشۈرۈۋاتىدۇ…",
            up_to_date: "سىز ئەڭ يېڭى نەشرىدە.",
            update_available: "DroidNest {version} چىقتى.",
            download_update: "چۈشۈرۈش",
            dismiss: "كېيىن",
            update_failed: "يېڭىلاشنى تەكشۈرۈش مەغلۇپ بولدى: {error}",
            feedback: "پىكىر / مەسىلە دوكلات قىلىش",
            feedback_desc: "خاتىرە zip چىقىرىپ، ئالدىن تولدۇرۇلغان GitHub issue ئاچىدۇ. خاتىرىلەردىن ئىشلەتكۈچى نامى ۋە ئېلخەت ئۆچۈرۈلىدۇ؛ ھېچنېمە ئاپتوماتىك يوللانمايدۇ. چۈشەندۈرۈش خاتىرىدىن ئاپتوماتىك يېزىلىدۇ — تەكشۈرۈپ يوللاڭ.",
            feedback_btn: "خاتىرىنى چىقىرىپ issue ئېچىش",
            copy_diag: "دىئاگنوزنى كۆچۈرۈش",
            copied: "دىئاگنوز كۆچۈرۈلدى.",
            feedback_saved: "{path} ساقلاندى — issue غا قوشۇڭ.",
            feedback_failed: "چىقىرىش مەغلۇپ بولدى: {error}",
        },
        Lang::Bn => Raw {
            auto_update: "আপডেট খুঁজুন",
            auto_update_desc: "শুরুতে GitHub Releases পরীক্ষা করে। নিজে থেকে কিছু ইনস্টল হয় না।",
            check_update: "এখন পরীক্ষা করুন",
            checking: "পরীক্ষা চলছে…",
            up_to_date: "আপনি সর্বশেষ সংস্করণে আছেন।",
            update_available: "DroidNest {version} পাওয়া যাচ্ছে।",
            download_update: "ডাউনলোড",
            dismiss: "পরে",
            update_failed: "আপডেট পরীক্ষা ব্যর্থ: {error}",
            feedback: "মতামত / সমস্যা জানান",
            feedback_desc: "লগের zip রপ্তানি করে আগে থেকে ভরা GitHub issue খোলে। লগ থেকে ব্যবহারকারীর নাম ও ইমেল মুছে ফেলা হয়; কিছুই স্বয়ংক্রিয়ভাবে আপলোড হয় না। বিবরণ লগ থেকে নিজে নিজে লেখা হয় — দেখে পাঠালেই হবে।",
            feedback_btn: "লগ রপ্তানি ও issue খুলুন",
            copy_diag: "ডায়াগনস্টিক কপি করুন",
            copied: "ডায়াগনস্টিক কপি হয়েছে।",
            feedback_saved: "{path} এ সংরক্ষিত — issue-তে সংযুক্ত করুন।",
            feedback_failed: "রপ্তানি ব্যর্থ: {error}",
        },
        Lang::Hi => Raw {
            auto_update: "अपडेट जाँचें",
            auto_update_desc: "शुरुआत पर GitHub Releases जाँचता है। कुछ भी अपने आप इंस्टॉल नहीं होता।",
            check_update: "अभी जाँचें",
            checking: "जाँच हो रही है…",
            up_to_date: "आप नवीनतम संस्करण पर हैं।",
            update_available: "DroidNest {version} उपलब्ध है।",
            download_update: "डाउनलोड",
            dismiss: "बाद में",
            update_failed: "अपडेट जाँच विफल: {error}",
            feedback: "प्रतिक्रिया / समस्या बताएँ",
            feedback_desc: "लॉग zip निर्यात करता है और पहले से भरा GitHub issue खोलता है। लॉग से उपयोगकर्ता नाम और ईमेल हटाए जाते हैं; कुछ भी अपने आप अपलोड नहीं होता। विवरण लॉग से अपने आप लिखा जाता है — जाँचकर भेज दें।",
            feedback_btn: "लॉग निर्यात करें और issue खोलें",
            copy_diag: "डायग्नोस्टिक्स कॉपी करें",
            copied: "डायग्नोस्टिक्स कॉपी हो गया।",
            feedback_saved: "{path} पर सहेजा गया — issue में संलग्न करें।",
            feedback_failed: "निर्यात विफल: {error}",
        },
        Lang::Ms => Raw {
            auto_update: "Semak kemas kini",
            auto_update_desc: "Semak GitHub Releases semasa mula. Tiada apa dipasang sendiri.",
            check_update: "Semak sekarang",
            checking: "Menyemak…",
            up_to_date: "Anda sudah terkini.",
            update_available: "DroidNest {version} tersedia.",
            download_update: "Muat turun",
            dismiss: "Kemudian",
            update_failed: "Semakan kemas kini gagal: {error}",
            feedback: "Maklum balas / laporkan masalah",
            feedback_desc: "Eksport zip log dan buka issue GitHub yang telah diisi. Log dibersihkan daripada nama pengguna dan e-mel; tiada apa dimuat naik secara automatik. Penerangan ditulis untuk anda dari log — semak dan hantar sahaja.",
            feedback_btn: "Eksport log & buka issue",
            copy_diag: "Salin diagnostik",
            copied: "Diagnostik disalin.",
            feedback_saved: "Disimpan di {path} — lampirkan pada issue.",
            feedback_failed: "Eksport gagal: {error}",
        },
        Lang::Kk => Raw {
            auto_update: "Жаңартуларды тексеру",
            auto_update_desc: "Іске қосылғанда GitHub Releases тексереді. Ештеңе өздігінен орнатылмайды.",
            check_update: "Қазір тексеру",
            checking: "Тексерілуде…",
            up_to_date: "Сізде соңғы нұсқа.",
            update_available: "DroidNest {version} қолжетімді.",
            download_update: "Жүктеу",
            dismiss: "Кейін",
            update_failed: "Жаңартуды тексеру сәтсіз: {error}",
            feedback: "Кері байланыс / мәселені хабарлау",
            feedback_desc: "Лог zip экспорттап, алдын ала толтырылған GitHub issue ашады. Логтардан пайдаланушы аты мен пошта өшіріледі; ештеңе автоматты жүктелмейді. Сипаттама логтан өзі жазылады — тексеріп жіберіңіз.",
            feedback_btn: "Логты экспорттап issue ашу",
            copy_diag: "Диагностиканы көшіру",
            copied: "Диагностика көшірілді.",
            feedback_saved: "{path} сақталды — issue-ға тіркеңіз.",
            feedback_failed: "Экспорт сәтсіз: {error}",
        },
        Lang::KkArab => Raw {
            auto_update: "جاڭارتۋلاردى تەكسەرۋ",
            auto_update_desc: "ىسكە قوسىلعاندا GitHub Releases تەكسەرەدى. ەشتەڭە ءوزدىگىنەن ورناتىلمايدى.",
            check_update: "قازىر تەكسەرۋ",
            checking: "تەكسەرىلۋدە…",
            up_to_date: "سىزدە سوڭعى نۇسقا.",
            update_available: "DroidNest {version} قولجەتىمدى.",
            download_update: "جۇكتەۋ",
            dismiss: "كەيىن",
            update_failed: "جاڭارتۋدى تەكسەرۋ ساتسىز: {error}",
            feedback: "كەرى بايلانىس / ماسەلەنى حابارلاۋ",
            feedback_desc: "لوگ zip ەكسپورتتاپ، الدىن الا تولتىرىلعان GitHub issue اشادى. لوگتاردان پايدالانۋشى اتى مەن پوشتا وشىرىلەدى؛ ەشتەڭە اۆتوماتتى جۇكتەلمەيدى. سيپاتتاما لوگتان ءوزى جازىلادى — تەكسەرىپ جىبەرىڭىز.",
            feedback_btn: "لوگتى ەكسپورتتاپ issue اشۋ",
            copy_diag: "ديياگنوستيكانى كوشىرۋ",
            copied: "ديياگنوستيكا كوشىرىلدى.",
            feedback_saved: "{path} ساقتالدى — issue-عا تىركەڭىز.",
            feedback_failed: "ەكسپورت ساتسىز: {error}",
        },
        Lang::Ar => Raw {
            auto_update: "التحقق من التحديثات",
            auto_update_desc: "يتحقق من GitHub Releases عند بدء التشغيل. لا يُثبَّت شيء تلقائيًا.",
            check_update: "تحقق الآن",
            checking: "جارٍ التحقق…",
            up_to_date: "أنت على أحدث إصدار.",
            update_available: "DroidNest {version} متاح.",
            download_update: "تنزيل",
            dismiss: "لاحقًا",
            update_failed: "فشل التحقق من التحديث: {error}",
            feedback: "ملاحظات / الإبلاغ عن مشكلة",
            feedback_desc: "يصدّر ملف zip للسجلات ويفتح issue في GitHub معبأة مسبقًا. تُنظَّف السجلات من أسماء المستخدمين والبريد؛ لا يُرفع شيء تلقائيًا. يُكتب الوصف لك من السجل — راجعه وأرسله فقط.",
            feedback_btn: "تصدير السجلات وفتح issue",
            copy_diag: "نسخ التشخيص",
            copied: "تم نسخ التشخيص.",
            feedback_saved: "تم الحفظ في {path} — أرفقه بالـ issue.",
            feedback_failed: "فشل التصدير: {error}",
        },
        Lang::Az => Raw {
            auto_update: "Yeniləmələri yoxla",
            auto_update_desc: "Başlanğıcda GitHub Releases yoxlanılır. Heç nə özü quraşdırılmır.",
            check_update: "İndi yoxla",
            checking: "Yoxlanılır…",
            up_to_date: "Ən son versiyadasınız.",
            update_available: "DroidNest {version} mövcuddur.",
            download_update: "Yüklə",
            dismiss: "Sonra",
            update_failed: "Yeniləmə yoxlaması alınmadı: {error}",
            feedback: "Rəy / problem bildir",
            feedback_desc: "Jurnal zip-i ixrac edir və əvvəlcədən doldurulmuş GitHub issue açır. Jurnallar istifadəçi adları və e-poçtlardan təmizlənir; heç nə avtomatik yüklənmir. Təsvir jurnaldan sizin üçün yazılır — sadəcə yoxlayıb göndərin.",
            feedback_btn: "Jurnalları ixrac et və issue aç",
            copy_diag: "Diaqnostikanı köçür",
            copied: "Diaqnostika köçürüldü.",
            feedback_saved: "{path} saxlanıldı — issue-ya əlavə edin.",
            feedback_failed: "Rəy ixracı alınmadı: {error}",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare() {
        assert!(is_newer("v1.0.1", "1.0.0"));
        assert!(is_newer("1.1", "1.0.9"));
        assert!(is_newer("v2.0.0", "1.9.9"));
        assert!(!is_newer("v1.0.0", "1.0.0"));
        assert!(!is_newer("v0.9.9", "1.0.0"));
        assert!(!is_newer("garbage", "1.0.0"));
    }

    #[test]
    fn asset_pick_per_os() {
        let assets: Vec<(String, String)> = [
            "DroidNest-win64.zip",
            "runtime.zip",
            "DroidNest-v1.0.0-linux-x86_64.tar.gz",
            "DroidNest_1.0.0_amd64.deb",
            "DroidNest-1.0.0-x86_64.AppImage",
            "DroidNest-1.0.0-macos-universal.zip",
            "DroidNest-1.0.0-macos-arm64.zip",
        ]
        .iter()
        .map(|n| (n.to_string(), format!("https://example.com/{n}")))
        .collect();
        assert_eq!(pick_asset(&assets, "windows", "x86_64").unwrap().0, "DroidNest-win64.zip");
        assert_eq!(pick_asset(&assets, "linux", "x86_64").unwrap().0, "DroidNest-1.0.0-x86_64.AppImage");
        assert_eq!(pick_asset(&assets, "macos", "aarch64").unwrap().0, "DroidNest-1.0.0-macos-universal.zip");
    }

    #[test]
    fn sanitize_and_encode() {
        let s = sanitize("mail me at bob@example.com please");
        assert!(!s.contains("bob@example.com"), "{s}");
        assert_eq!(percent_encode("a b&c"), "a%20b%26c");
        let draft = draft_from_logs("DroidNest 1.0.0\n", "ready", Lang::En, &[]);
        assert!(draft.url.starts_with("https://github.com/sayyidlan/DroidNest/issues/new?title="));
        assert!(!draft.url.contains(' '));
    }

    #[test]
    fn draft_auto_writes_from_crash_log() {
        let logs = vec![(
            "crash.log".to_string(),
            "[2026-12-13 13:00:00] panic: index out of bounds\nbacktrace line".to_string(),
        )];
        let d = draft_from_logs("DroidNest 1.0.0\nOS: windows\n", "ready", Lang::Zh, &logs);
        assert!(d.title.contains("panic: index out of bounds"), "{}", d.title);
        assert!(d.body.contains("## 概要"));
        assert!(d.body.contains("DroidNest 不崩溃"));
        assert!(d.body.contains("## 实际结果\npanic: index out of bounds"));
        assert!(d.body.contains("补一句你点了什么"));
        assert!(percent_encode(&d.body).len() <= 6500);
    }

    #[test]
    fn draft_picks_last_error_and_kind() {
        let logs = vec![(
            "droidnest.log".to_string(),
            "[t] starting\n[t] download failed: connection timed out\n[t] retrying".to_string(),
        )];
        let d = draft_from_logs("diag\n", "deploying", Lang::En, &logs);
        assert!(d.title.starts_with("[Bug] download failed"), "{}", d.title);
        assert!(d.body.contains("The download completes successfully."));
        assert!(d.body.contains("## Steps to reproduce"));
    }

    #[test]
    fn draft_no_error_and_all_languages() {
        for lang in Lang::ALL {
            let d = draft_from_logs("diag\n", "stopped", lang, &[]);
            assert!(d.title.starts_with("[Feedback]"), "{lang:?}");
            assert!(d.body.contains("stopped"), "{lang:?}: {}", d.body);
            assert!(d.body.contains("1. "), "{lang:?}");
            assert!(!d.url.contains(' '));
        }
    }

    #[test]
    fn draft_url_stays_within_limit() {
        let big = (0..200).map(|i| format!("[t] error line {i} {}", "x".repeat(200)))
            .collect::<Vec<_>>().join("\n");
        let logs = vec![("emulator.log".to_string(), big)];
        let d = draft_from_logs(&"diag line\n".repeat(50), "starting", Lang::En, &logs);
        assert!(percent_encode(&d.body).len() <= 7000, "{}", percent_encode(&d.body).len());
        assert!(d.body.contains("Android boots normally"));
    }

    #[test]
    fn all_languages_have_strings() {
        for lang in Lang::ALL {
            let s = strings(lang);
            assert!(!s.auto_update.is_empty());
            assert!(s.update_available.contains("{version}"), "{lang:?}");
            assert!(s.feedback_saved.contains("{path}"), "{lang:?}");
        }
    }
}
