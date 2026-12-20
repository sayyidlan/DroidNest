//! Localized display names for well-known system/Google packages.
//!
//! These win over raw dumpsys labels, which come out as
//! "Documentsui" / "Googlequicksearchbox" on the Play image, and —
//! crucially — they follow the *UI* language, so switching the
//! interface language renames the tiles immediately. Third-party
//! apps are not in this table and keep their real device label.
//!
//! Column order in every row matches `Lang::ALL`:
//! En, Zh, De, Es, Fr, Pt, Ru, It, Ug, Bn, Hi, Ms, Kk, KkArab, Ar, Az.

use super::Lang;

fn idx(lang: Lang) -> usize {
    match lang {
        Lang::En => 0,
        Lang::Zh => 1,
        Lang::De => 2,
        Lang::Es => 3,
        Lang::Fr => 4,
        Lang::Pt => 5,
        Lang::Ru => 6,
        Lang::It => 7,
        Lang::Ug => 8,
        Lang::Bn => 9,
        Lang::Hi => 10,
        Lang::Ms => 11,
        Lang::Kk => 12,
        Lang::KkArab => 13,
        Lang::Ar => 14,
        Lang::Az => 15,
    }
}

type Row = [&'static str; 16];

const PLAY_STORE: Row = [
    "Play Store", "Play 商店", "Play Store", "Play Store", "Play Store",
    "Play Store", "Google Play", "Play Store", "Play دۇكىنى", "Play স্টোর",
    "Play Store", "Play Store", "Play дүкені", "Play ٴدٴۇكەنى", "متجر Play",
    "Play Store",
];
const SETTINGS: Row = [
    "Settings", "设置", "Einstellungen", "Ajustes", "Paramètres",
    "Configurações", "Настройки", "Impostazioni", "تەڭشەكلەر", "সেটিংস",
    "सेटिंग्स", "Tetapan", "Баптаулар", "ٴباپتاۋلار", "الإعدادات",
    "Parametrlər",
];
const MAPS: Row = [
    "Maps", "地图", "Maps", "Mapas", "Maps",
    "Mapas", "Карты", "Maps", "خەرىتە", "মানচিত্র",
    "मानचित्र", "Peta", "Карталар", "كارتالار", "الخرائط",
    "Xəritələr",
];
const PHOTOS: Row = [
    "Photos", "相册", "Fotos", "Fotos", "Photos",
    "Fotos", "Фото", "Foto", "رەسىملەر", "ছবি",
    "फ़ोटो", "Foto", "Суреттер", "سۋرەتتەر", "الصور",
    "Şəkillər",
];
const CALENDAR: Row = [
    "Calendar", "日历", "Kalender", "Calendario", "Calendrier",
    "Calendário", "Календарь", "Calendario", "كالېندار", "ক্যালেন্ডার",
    "कैलेंडर", "Kalendar", "Күнтізбе", "كٴۇنتٴىزبە", "التقويم",
    "Təqvim",
];
const CLOCK: Row = [
    "Clock", "时钟", "Uhr", "Reloj", "Horloge",
    "Relógio", "Часы", "Orologio", "سائەت", "ঘড়ি",
    "घड़ी", "Jam", "Сағат", "ساعات", "الساعة",
    "Saat",
];
const CALCULATOR: Row = [
    "Calculator", "计算器", "Rechner", "Calculadora", "Calculatrice",
    "Calculadora", "Калькулятор", "Calcolatrice", "ھېسابلىغۇچ", "ক্যালকুলেটর",
    "कैलकुलेटर", "Kalkulator", "Калькулятор", "كالكۋلياتور", "الآلة الحاسبة",
    "Kalkulyator",
];
const CONTACTS: Row = [
    "Contacts", "通讯录", "Kontakte", "Contactos", "Contacts",
    "Contatos", "Контакты", "Contatti", "ئالاقىلىشىلار", "পরিচিতি",
    "संपर्क", "Kenalan", "Байланыстар", "بايلانىستار", "جهات الاتصال",
    "Kontaktlar",
];
const CONTACTS_ALT: Row = [
    "Contacts", "联系人", "Kontakte", "Contactos", "Contacts",
    "Contatos", "Контакты", "Contatti", "ئالاقىلىشىلار", "পরিচিতি",
    "संपर्क", "Kenalan", "Байланыстар", "بايلانىستار", "جهات الاتصال",
    "Kontaktlar",
];
const MESSAGES: Row = [
    "Messages", "信息", "Nachrichten", "Mensajes", "Messages",
    "Mensagens", "Сообщения", "Messaggi", "ئۇچۇرلار", "বার্তা",
    "संदेश", "Mesej", "Хабарлар", "حابارلار", "الرسائل",
    "Mesajlar",
];
const PHONE: Row = [
    "Phone", "电话", "Telefon", "Teléfono", "Téléphone",
    "Telefone", "Телефон", "Telefono", "تېلېفون", "ফোন",
    "फ़ोन", "Telefon", "Телефон", "تەلەفون", "الهاتف",
    "Telefon",
];
const CAMERA: Row = [
    "Camera", "相机", "Kamera", "Cámara", "Appareil photo",
    "Câmera", "Камера", "Fotocamera", "كامېرا", "ক্যামেরা",
    "कैमरा", "Kamera", "Камера", "كامەرا", "الكاميرا",
    "Kamera",
];
const DRIVE: Row = [
    "Drive", "云端硬盘", "Drive", "Drive", "Drive",
    "Drive", "Диск", "Drive", "بۇلۇت", "ড্রাইভ",
    "ड्राइव", "Drive", "Диск", "ديسك", "درايف",
    "Drive",
];
const FILES: Row = [
    "Files", "文件", "Dateien", "Archivos", "Fichiers",
    "Arquivos", "Файлы", "File", "ھۆججەتلەر", "ফাইল",
    "फ़ाइल", "Fail", "Файлдар", "فايلدار", "الملفات",
    "Fayllar",
];
const WELLBEING: Row = [
    "Digital Wellbeing", "数字健康", "Digital Wellbeing", "Bienestar digital",
    "Bien-être numérique", "Bem-estar digital", "Цифровое благополучие",
    "Benessere digitale", "رەقەملىك ساغلاملىق", "ডিজিটাল সুস্থতা",
    "डिजिटल वेलबीइंग", "Kesejahteraan Digital", "Цифрлық әл-ауқат",
    "ساندىق ٴال-اۋقات", "الرفاهية الرقمية",
    "Rəqəmsal rifah",
];
const SIM_TOOLKIT: Row = [
    "SIM Toolkit", "SIM 工具包", "SIM-Toolkit", "Kit de herramientas SIM",
    "Boîte à outils SIM", "Kit de ferramentas SIM", "SIM-меню", "Toolkit SIM",
    "SIM قوراللىرى", "SIM টুলকিট", "SIM टूलकिट", "Kit Alat SIM",
    "SIM құралдары", "SIM قۇرالدارى", "أدوات SIM",
    "SIM alətlər dəsti",
];
const RESTORE: Row = [
    "Restore", "恢复", "Wiederherstellen", "Restaurar", "Restaurer",
    "Restaurar", "Восстановление", "Ripristino", "ئەسلىگە كەلتۈرۈش", "পুনরুদ্ধার",
    "पुनर्स्थापना", "Pulihkan", "Қалпына келтіру", "قالپىنا كەلتٴىرۋ", "الاستعادة",
    "Bərpa",
];
const FEEDBACK: Row = [
    "Feedback", "反馈", "Feedback", "Comentarios", "Commentaires",
    "Feedback", "Отзыв", "Feedback", "پىكىر", "মতামত",
    "फ़ीडबैक", "Maklum balas", "Кері байланыс", "كەرى بايلانىس", "الملاحظات",
    "Rəy",
];
const DEVICE_HEALTH: Row = [
    "Device Health", "设备健康", "Geräteintegrität", "Salud del dispositivo",
    "État de l’appareil", "Integridade do dispositivo", "Состояние устройства",
    "Integrità del dispositivo", "ئۈسكۈنە ساغلاملىقى", "ডিভাইসের অবস্থা",
    "डिवाइस की स्थिति", "Kesihatan Peranti", "Құрылғы күйі",
    "قۇرىلعى كٴۇيٴى", "حالة الجهاز",
    "Cihazın vəziyyəti",
];
const WECHAT: Row = [
    "WeChat", "微信", "WeChat", "WeChat", "WeChat",
    "WeChat", "WeChat", "WeChat", "WeChat", "WeChat",
    "WeChat", "WeChat", "WeChat", "WeChat", "WeChat",
    "WeChat",
];

/// Localized name for a well-known package, or None for
/// third-party apps (which keep their real device label).
pub fn known_app_label(package: &str, lang: Lang) -> Option<&'static str> {
    let row: &Row = match package {
        "com.android.vending" => &PLAY_STORE,
        "com.android.settings" => &SETTINGS,
        "com.google.android.apps.maps" => &MAPS,
        "com.google.android.apps.photos" => &PHOTOS,
        "com.google.android.calendar" => &CALENDAR,
        "com.google.android.deskclock" => &CLOCK,
        "com.google.android.calculator" => &CALCULATOR,
        "com.google.android.contacts" => &CONTACTS,
        "com.android.contacts" => &CONTACTS_ALT,
        "com.google.android.apps.messaging" => &MESSAGES,
        "com.google.android.dialer" => &PHONE,
        "com.android.camera2" => &CAMERA,
        "com.google.android.apps.docs" => &DRIVE,
        "com.google.android.documentsui" | "com.android.documentsui"
        | "com.google.android.apps.nbu.files" => &FILES,
        "com.google.android.apps.wellbeing" => &WELLBEING,
        "com.android.stk" => &SIM_TOOLKIT,
        "com.google.android.apps.restore" => &RESTORE,
        "com.google.android.feedback" => &FEEDBACK,
        "com.google.android.apps.turbo" => &DEVICE_HEALTH,
        "com.tencent.mm" => &WECHAT,
        // Brand names are the same in every language.
        "com.android.chrome" => return Some("Chrome"),
        "com.google.android.gm" => return Some("Gmail"),
        "com.google.android.youtube" => return Some("YouTube"),
        "com.google.android.apps.youtube.music" => return Some("YouTube Music"),
        "com.google.android.googlequicksearchbox" => return Some("Google"),
        "com.google.android.apps.nexuslauncher" => return Some("Pixel Launcher"),
        "com.android.launcher3" => return Some("Launcher"),
        "app.lawnchair" => return Some("Lawnchair"),
        _ => return None,
    };
    Some(row[idx(lang)])
}

/// Android locale tags to try, best first, when picking a device
/// label (`application-label-<locale>`) for the UI language.
pub fn locale_candidates(lang: Lang) -> &'static [&'static str] {
    match lang {
        Lang::En => &["en", "en-US", "en-GB"],
        Lang::Zh => &["zh-CN", "zh", "zh-TW", "zh-HK"],
        Lang::De => &["de", "de-DE"],
        Lang::Es => &["es", "es-ES", "es-US"],
        Lang::Fr => &["fr", "fr-FR"],
        Lang::Pt => &["pt", "pt-BR", "pt-PT"],
        Lang::Ru => &["ru", "ru-RU"],
        Lang::It => &["it", "it-IT"],
        Lang::Ug => &["ug", "ug-CN"],
        Lang::Bn => &["bn", "bn-BD", "bn-IN"],
        Lang::Hi => &["hi", "hi-IN"],
        Lang::Ms => &["ms", "ms-MY", "in", "id"],
        Lang::Kk => &["kk", "kk-KZ"],
        Lang::KkArab => &["kk-Arab", "kk"],
        Lang::Ar => &["ar", "ar-EG", "ar-SA"],
        Lang::Az => &["az", "az-AZ"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_names_follow_language() {
        // The reported bug: German UI, Chinese tile names.
        assert_eq!(
            known_app_label("com.google.android.calendar", Lang::De),
            Some("Kalender")
        );
        assert_eq!(
            known_app_label("com.google.android.calendar", Lang::Zh),
            Some("日历")
        );
        assert_eq!(
            known_app_label("com.android.settings", Lang::En),
            Some("Settings")
        );
        // Every known package has a non-empty name in all 16.
        for pkg in [
            "com.android.vending",
            "com.android.settings",
            "com.google.android.apps.maps",
            "com.google.android.apps.photos",
            "com.google.android.calendar",
            "com.google.android.deskclock",
            "com.google.android.calculator",
            "com.google.android.contacts",
            "com.android.contacts",
            "com.google.android.apps.messaging",
            "com.google.android.dialer",
            "com.android.camera2",
            "com.google.android.apps.docs",
            "com.google.android.documentsui",
            "com.google.android.apps.wellbeing",
            "com.android.stk",
            "com.google.android.apps.restore",
            "com.google.android.feedback",
            "com.google.android.apps.turbo",
        ] {
            for lang in Lang::ALL {
                let name = known_app_label(pkg, lang).unwrap();
                assert!(!name.trim().is_empty(), "{pkg} {lang:?}");
            }
            // Non-Chinese UI must not show the Chinese name.
            assert_ne!(
                known_app_label(pkg, Lang::De),
                known_app_label(pkg, Lang::Zh),
                "{pkg} still Chinese in German"
            );
        }
        // Third-party apps keep their real name.
        assert_eq!(known_app_label("com.example.coolapp", Lang::De), None);
    }
}
