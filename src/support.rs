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
use std::path::{Path, PathBuf};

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
    let agent = crate::download::agent();
    let mut resp = agent
        .get(&url)
        .header("User-Agent", &format!("DroidNest/{CURRENT_VERSION}"))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?;
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let tag = v
        .get("tag_name")
        .and_then(|t| t.as_str())
        .ok_or_else(|| "no tag_name in release".to_string())?;
    if !is_newer(tag, CURRENT_VERSION) {
        return Ok(None);
    }
    let release_url = v
        .get("html_url")
        .and_then(|t| t.as_str())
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
    let picked = pick_asset(&assets, crate::platform::os_key(), arch);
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

/// Write the feedback zip (diagnostics + sanitized logs) into
/// `<data_dir>/feedback/` and return its path.
pub fn export_feedback_zip(diag: &str) -> Result<PathBuf, String> {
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
    let data = crate::settings::data_dir();
    for name in ["droidnest.log", "droidnest.log.1", "emulator.log", "crash.log"] {
        if let Ok(text) = std::fs::read_to_string(data.join(name)) {
            if !text.trim().is_empty() {
                add(name, &sanitize(&tail(&text, 400, 256 * 1024)))?;
            }
        }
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

/// Prefilled GitHub issue URL. Body stays short (URL limits);
/// the full logs travel in the zip the user attaches.
pub fn issue_url(diag: &str) -> String {
    let title = format!("[Feedback] DroidNest {CURRENT_VERSION} on {}", crate::platform::os_key());
    let body = format!(
        "Describe the problem:\n\n\nSteps to reproduce:\n\n\n---\nDiagnostics:\n```\n{diag}```\n\
         Please attach the exported droidnest-feedback-*.zip (Settings → Feedback).\n"
    );
    format!(
        "https://github.com/{REPO}/issues/new?title={}&body={}",
        percent_encode(&title),
        percent_encode(&body)
    )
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

// ---------- localized strings (15 languages) ----------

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
            feedback_desc: "Exports a log zip and opens a prefilled GitHub issue. Logs are cleaned of usernames and e-mail addresses; nothing is uploaded automatically.",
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
            feedback_desc: "导出日志压缩包并打开预填好的 GitHub issue。日志会去掉用户名和邮箱，不会自动上传任何东西。",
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
            feedback_desc: "Exportiert ein Log-Zip und öffnet ein vorausgefülltes GitHub-Issue. Logs werden von Benutzernamen und E-Mails bereinigt; nichts wird automatisch hochgeladen.",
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
            feedback_desc: "Exporta un zip con registros y abre un issue de GitHub prellenado. Los registros se limpian de nombres de usuario y correos; nada se sube automáticamente.",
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
            feedback_desc: "Exporte un zip de journaux et ouvre une issue GitHub préremplie. Les journaux sont nettoyés des noms d'utilisateur et e-mails ; rien n'est envoyé automatiquement.",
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
            feedback_desc: "Exporta um zip de logs e abre uma issue do GitHub pré-preenchida. Os logs são limpos de nomes de usuário e e-mails; nada é enviado automaticamente.",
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
            feedback_desc: "Экспортирует zip с логами и открывает заполненный GitHub issue. Из логов удаляются имена пользователей и адреса почты; ничего не загружается автоматически.",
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
            feedback_desc: "Esporta uno zip dei log e apre una issue GitHub precompilata. I log sono ripuliti da nomi utente ed e-mail; nulla viene caricato automaticamente.",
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
            feedback_desc: "خاتىرە zip چىقىرىپ، ئالدىن تولدۇرۇلغان GitHub issue ئاچىدۇ. خاتىرىلەردىن ئىشلەتكۈچى نامى ۋە ئېلخەت ئۆچۈرۈلىدۇ؛ ھېچنېمە ئاپتوماتىك يوللانمايدۇ.",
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
            feedback_desc: "লগের zip রপ্তানি করে আগে থেকে ভরা GitHub issue খোলে। লগ থেকে ব্যবহারকারীর নাম ও ইমেল মুছে ফেলা হয়; কিছুই স্বয়ংক্রিয়ভাবে আপলোড হয় না।",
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
            feedback_desc: "लॉग zip निर्यात करता है और पहले से भरा GitHub issue खोलता है। लॉग से उपयोगकर्ता नाम और ईमेल हटाए जाते हैं; कुछ भी अपने आप अपलोड नहीं होता।",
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
            feedback_desc: "Eksport zip log dan buka issue GitHub yang telah diisi. Log dibersihkan daripada nama pengguna dan e-mel; tiada apa dimuat naik secara automatik.",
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
            feedback_desc: "Лог zip экспорттап, алдын ала толтырылған GitHub issue ашады. Логтардан пайдаланушы аты мен пошта өшіріледі; ештеңе автоматты жүктелмейді.",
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
            feedback_desc: "لوگ zip ەكسپورتتاپ، الدىن الا تولتىرىلعان GitHub issue اشادى. لوگتاردان پايدالانۋشى اتى مەن پوشتا وشىرىلەدى؛ ەشتەڭە اۆتوماتتى جۇكتەلمەيدى.",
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
            feedback_desc: "يصدّر ملف zip للسجلات ويفتح issue في GitHub معبأة مسبقًا. تُنظَّف السجلات من أسماء المستخدمين والبريد؛ لا يُرفع شيء تلقائيًا.",
            feedback_btn: "تصدير السجلات وفتح issue",
            copy_diag: "نسخ التشخيص",
            copied: "تم نسخ التشخيص.",
            feedback_saved: "تم الحفظ في {path} — أرفقه بالـ issue.",
            feedback_failed: "فشل التصدير: {error}",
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
        let url = issue_url("DroidNest 1.0.0\n");
        assert!(url.starts_with("https://github.com/sayyidlan/DroidNest/issues/new?title="));
        assert!(!url.contains(' '));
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
