//! Built-in Rime IME (Trime + rime-ice) UI + log strings, 15 languages.

use super::log::current;
use super::Lang;
use crate::rtl;

macro_rules! ime_struct {
    ($($field:ident),* $(,)?) => {
        pub struct ImeStrings { $(pub $field: String,)* }
        struct Raw { $($field: &'static str,)* }
        impl ImeStrings {
            fn from_raw(raw: Raw, rtl: bool) -> ImeStrings {
                ImeStrings { $($field: rtl::visual(raw.$field, rtl),)* }
            }
        }
    };
}

ime_struct! {
    ime_title, ime_desc, ime_update_btn, ime_updating, ime_ready_hint,
    log_installing, log_deploying, log_ready, log_failed,
    log_updating, log_updated
}

pub fn ime_strings(lang: Lang) -> ImeStrings {
    let raw = match lang {
        Lang::En => Raw {
            ime_title: "Chinese input (Rime)",
            ime_desc: "Built-in Trime with the full rime-ice dictionary, set as the default keyboard on first start. First use compiles the dictionary and may take a minute.",
            ime_update_btn: "Update input method & dictionary",
            ime_updating: "Updating…",
            ime_ready_hint: "Preparing the Chinese keyboard (first time only)…",
            log_installing: "Installing the built-in Rime keyboard (Trime)…",
            log_deploying: "Deploying the full rime-ice dictionary; first keyboard open compiles it and may take a minute…",
            log_ready: "Rime keyboard ready and set as default.",
            log_failed: "Rime keyboard setup failed: {error}",
            log_updating: "Checking for Trime / rime-ice updates…",
            log_updated: "Input method and dictionary updated.",
        },
        Lang::Zh => Raw {
            ime_title: "中文输入法（Rime）",
            ime_desc: "内置同文输入法加完整雾凇拼音词库，首次启动自动装好并设为默认键盘。第一次打开键盘要编译词库，可能等一分钟。",
            ime_update_btn: "检查/更新输入法词库",
            ime_updating: "更新中…",
            ime_ready_hint: "正在准备中文键盘（仅首次）…",
            log_installing: "正在安装内置 Rime 输入法（同文）…",
            log_deploying: "正在部署完整雾凇拼音词库；第一次打开键盘会编译词库，可能等一分钟…",
            log_ready: "Rime 输入法已就绪并设为默认键盘。",
            log_failed: "Rime 输入法设置失败：{error}",
            log_updating: "正在检查同文 / 雾凇拼音更新…",
            log_updated: "输入法和词库已更新。",
        },
        Lang::De => Raw {
            ime_title: "Chinesische Eingabe (Rime)",
            ime_desc: "Eingebautes Trime mit dem vollständigen rime-ice-Wörterbuch, beim ersten Start als Standardtastatur gesetzt. Die erste Nutzung kompiliert das Wörterbuch und kann eine Minute dauern.",
            ime_update_btn: "Eingabemethode & Wörterbuch aktualisieren",
            ime_updating: "Aktualisiere…",
            ime_ready_hint: "Chinesische Tastatur wird vorbereitet (nur beim ersten Mal)…",
            log_installing: "Eingebaute Rime-Tastatur (Trime) wird installiert…",
            log_deploying: "Vollständiges rime-ice-Wörterbuch wird bereitgestellt; das erste Öffnen kompiliert es und kann eine Minute dauern…",
            log_ready: "Rime-Tastatur bereit und als Standard gesetzt.",
            log_failed: "Rime-Tastatur konnte nicht eingerichtet werden: {error}",
            log_updating: "Suche nach Trime- / rime-ice-Updates…",
            log_updated: "Eingabemethode und Wörterbuch aktualisiert.",
        },
        Lang::Es => Raw {
            ime_title: "Entrada en chino (Rime)",
            ime_desc: "Trime integrado con el diccionario completo rime-ice, como teclado predeterminado en el primer inicio. El primer uso compila el diccionario y puede tardar un minuto.",
            ime_update_btn: "Actualizar método de entrada y diccionario",
            ime_updating: "Actualizando…",
            ime_ready_hint: "Preparando el teclado chino (solo la primera vez)…",
            log_installing: "Instalando el teclado Rime integrado (Trime)…",
            log_deploying: "Desplegando el diccionario completo rime-ice; la primera apertura lo compila y puede tardar un minuto…",
            log_ready: "Teclado Rime listo y establecido como predeterminado.",
            log_failed: "No se pudo configurar el teclado Rime: {error}",
            log_updating: "Buscando actualizaciones de Trime / rime-ice…",
            log_updated: "Método de entrada y diccionario actualizados.",
        },
        Lang::Fr => Raw {
            ime_title: "Saisie chinoise (Rime)",
            ime_desc: "Trime intégré avec le dictionnaire rime-ice complet, défini comme clavier par défaut au premier démarrage. La première utilisation compile le dictionnaire et peut prendre une minute.",
            ime_update_btn: "Mettre à jour la saisie et le dictionnaire",
            ime_updating: "Mise à jour…",
            ime_ready_hint: "Préparation du clavier chinois (première fois seulement)…",
            log_installing: "Installation du clavier Rime intégré (Trime)…",
            log_deploying: "Déploiement du dictionnaire rime-ice complet ; la première ouverture le compile et peut prendre une minute…",
            log_ready: "Clavier Rime prêt et défini par défaut.",
            log_failed: "Échec de la configuration du clavier Rime : {error}",
            log_updating: "Recherche de mises à jour Trime / rime-ice…",
            log_updated: "Saisie et dictionnaire mis à jour.",
        },
        Lang::Pt => Raw {
            ime_title: "Entrada em chinês (Rime)",
            ime_desc: "Trime integrado com o dicionário completo rime-ice, definido como teclado padrão na primeira inicialização. O primeiro uso compila o dicionário e pode levar um minuto.",
            ime_update_btn: "Atualizar método de entrada e dicionário",
            ime_updating: "Atualizando…",
            ime_ready_hint: "Preparando o teclado chinês (só na primeira vez)…",
            log_installing: "Instalando o teclado Rime integrado (Trime)…",
            log_deploying: "Implantando o dicionário completo rime-ice; a primeira abertura o compila e pode levar um minuto…",
            log_ready: "Teclado Rime pronto e definido como padrão.",
            log_failed: "Falha ao configurar o teclado Rime: {error}",
            log_updating: "Procurando atualizações do Trime / rime-ice…",
            log_updated: "Método de entrada e dicionário atualizados.",
        },
        Lang::Ru => Raw {
            ime_title: "Китайский ввод (Rime)",
            ime_desc: "Встроенный Trime с полным словарём rime-ice, при первом запуске становится клавиатурой по умолчанию. Первое использование компилирует словарь и может занять минуту.",
            ime_update_btn: "Обновить метод ввода и словарь",
            ime_updating: "Обновление…",
            ime_ready_hint: "Подготовка китайской клавиатуры (только в первый раз)…",
            log_installing: "Установка встроенной клавиатуры Rime (Trime)…",
            log_deploying: "Развёртывание полного словаря rime-ice; первое открытие компилирует его и может занять минуту…",
            log_ready: "Клавиатура Rime готова и установлена по умолчанию.",
            log_failed: "Не удалось настроить клавиатуру Rime: {error}",
            log_updating: "Проверка обновлений Trime / rime-ice…",
            log_updated: "Метод ввода и словарь обновлены.",
        },
        Lang::It => Raw {
            ime_title: "Input cinese (Rime)",
            ime_desc: "Trime integrato con il dizionario completo rime-ice, impostato come tastiera predefinita al primo avvio. Il primo uso compila il dizionario e può richiedere un minuto.",
            ime_update_btn: "Aggiorna metodo di input e dizionario",
            ime_updating: "Aggiornamento…",
            ime_ready_hint: "Preparazione della tastiera cinese (solo la prima volta)…",
            log_installing: "Installazione della tastiera Rime integrata (Trime)…",
            log_deploying: "Distribuzione del dizionario completo rime-ice; la prima apertura lo compila e può richiedere un minuto…",
            log_ready: "Tastiera Rime pronta e impostata come predefinita.",
            log_failed: "Configurazione tastiera Rime fallita: {error}",
            log_updating: "Controllo aggiornamenti Trime / rime-ice…",
            log_updated: "Metodo di input e dizionario aggiornati.",
        },
        Lang::Ms => Raw {
            ime_title: "Input Cina (Rime)",
            ime_desc: "Trime terbina dalam dengan kamus penuh rime-ice, ditetapkan sebagai papan kekunci lalai pada permulaan pertama. Penggunaan pertama menyusun kamus dan mungkin mengambil masa seminit.",
            ime_update_btn: "Kemas kini kaedah input & kamus",
            ime_updating: "Mengemas kini…",
            ime_ready_hint: "Menyediakan papan kekunci Cina (kali pertama sahaja)…",
            log_installing: "Memasang papan kekunci Rime terbina dalam (Trime)…",
            log_deploying: "Menggunakan kamus penuh rime-ice; pembukaan pertama menyusunnya dan mungkin mengambil masa seminit…",
            log_ready: "Papan kekunci Rime sedia dan ditetapkan sebagai lalai.",
            log_failed: "Persediaan papan kekunci Rime gagal: {error}",
            log_updating: "Menyemak kemas kini Trime / rime-ice…",
            log_updated: "Kaedah input dan kamus dikemas kini.",
        },
        Lang::Kk => Raw {
            ime_title: "Қытайша енгізу (Rime)",
            ime_desc: "Толық rime-ice сөздігі бар кірістірілген Trime, алғашқы іске қосуда әдепкі пернетақта болады. Алғашқы қолдану сөздікті құрастырады және бір минут алуы мүмкін.",
            ime_update_btn: "Енгізу әдісі мен сөздікті жаңарту",
            ime_updating: "Жаңартылуда…",
            ime_ready_hint: "Қытай пернетақтасы дайындалуда (тек алғаш рет)…",
            log_installing: "Кірістірілген Rime пернетақтасы (Trime) орнатылуда…",
            log_deploying: "Толық rime-ice сөздігі орналастырылуда; алғашқы ашу оны құрастырады және бір минут алуы мүмкін…",
            log_ready: "Rime пернетақтасы дайын және әдепкі болып орнатылды.",
            log_failed: "Rime пернетақтасын орнату сәтсіз: {error}",
            log_updating: "Trime / rime-ice жаңартулары тексерілуде…",
            log_updated: "Енгізу әдісі мен сөздік жаңартылды.",
        },
        Lang::Hi => Raw {
            ime_title: "चीनी इनपुट (Rime)",
            ime_desc: "पूर्ण rime-ice शब्दकोश के साथ अंतर्निहित Trime, पहली शुरुआत पर डिफ़ॉल्ट कीबोर्ड बनता है। पहला उपयोग शब्दकोश संकलित करता है और एक मिनट लग सकता है।",
            ime_update_btn: "इनपुट विधि और शब्दकोश अपडेट करें",
            ime_updating: "अपडेट हो रहा है…",
            ime_ready_hint: "चीनी कीबोर्ड तैयार हो रहा है (केवल पहली बार)…",
            log_installing: "अंतर्निहित Rime कीबोर्ड (Trime) इंस्टॉल हो रहा है…",
            log_deploying: "पूर्ण rime-ice शब्दकोश तैनात हो रहा है; पहला खोलना इसे संकलित करता है और एक मिनट लग सकता है…",
            log_ready: "Rime कीबोर्ड तैयार है और डिफ़ॉल्ट सेट है।",
            log_failed: "Rime कीबोर्ड सेटअप विफल: {error}",
            log_updating: "Trime / rime-ice अपडेट जाँच रहे हैं…",
            log_updated: "इनपुट विधि और शब्दकोश अपडेट हुए।",
        },
        Lang::Bn => Raw {
            ime_title: "চীনা ইনপুট (Rime)",
            ime_desc: "সম্পূর্ণ rime-ice অভিধানসহ অন্তর্নির্মিত Trime, প্রথম শুরুতে ডিফল্ট কীবোর্ড হয়। প্রথম ব্যবহারে অভিধান কম্পাইল হয় এবং এক মিনিট লাগতে পারে।",
            ime_update_btn: "ইনপুট পদ্ধতি ও অভিধান আপডেট করুন",
            ime_updating: "আপডেট হচ্ছে…",
            ime_ready_hint: "চীনা কীবোর্ড প্রস্তুত হচ্ছে (শুধু প্রথমবার)…",
            log_installing: "অন্তর্নির্মিত Rime কীবোর্ড (Trime) ইনস্টল হচ্ছে…",
            log_deploying: "সম্পূর্ণ rime-ice অভিধান মোতায়েন হচ্ছে; প্রথম খোলায় এটি কম্পাইল হয় এবং এক মিনিট লাগতে পারে…",
            log_ready: "Rime কীবোর্ড প্রস্তুত এবং ডিফল্ট সেট করা হয়েছে।",
            log_failed: "Rime কীবোর্ড সেটআপ ব্যর্থ: {error}",
            log_updating: "Trime / rime-ice আপডেট পরীক্ষা করা হচ্ছে…",
            log_updated: "ইনপুট পদ্ধতি ও অভিধান আপডেট হয়েছে।",
        },
        Lang::Ar => Raw {
            ime_title: "الإدخال الصيني (Rime)",
            ime_desc: "Trime مدمج مع قاموس rime-ice الكامل، يصبح لوحة المفاتيح الافتراضية عند أول تشغيل. أول استخدام يجمّع القاموس وقد يستغرق دقيقة.",
            ime_update_btn: "تحديث طريقة الإدخال والقاموس",
            ime_updating: "جارٍ التحديث…",
            ime_ready_hint: "جارٍ تجهيز لوحة المفاتيح الصينية (أول مرة فقط)…",
            log_installing: "جارٍ تثبيت لوحة مفاتيح Rime المدمجة (Trime)…",
            log_deploying: "جارٍ نشر قاموس rime-ice الكامل؛ أول فتح يجمّعه وقد يستغرق دقيقة…",
            log_ready: "لوحة مفاتيح Rime جاهزة ومضبوطة كافتراضية.",
            log_failed: "فشل إعداد لوحة مفاتيح Rime: {error}",
            log_updating: "جارٍ التحقق من تحديثات Trime / rime-ice…",
            log_updated: "تم تحديث طريقة الإدخال والقاموس.",
        },
        Lang::Ug => Raw {
            ime_title: "خەنزۇچە كىرگۈزۈش (Rime)",
            ime_desc: "تولۇق rime-ice لۇغىتى بىلەن ئىچكى Trime، تۇنجى قېتىم قوزغىتىلغاندا سۈكۈتتىكى كۇنۇپكا تاختىسى بولىدۇ. تۇنجى ئىشلىتىش لۇغەتنى تۈزىدۇ، بىر مىنۇت كېتىشى مۇمكىن.",
            ime_update_btn: "كىرگۈزۈش ئۇسۇلى ۋە لۇغەتنى يېڭىلاش",
            ime_updating: "يېڭىلىنىۋاتىدۇ…",
            ime_ready_hint: "خەنزۇچە كۇنۇپكا تاختىسى تەييارلىنىۋاتىدۇ (پەقەت تۇنجى قېتىم)…",
            log_installing: "ئىچكى Rime كۇنۇپكا تاختىسى (Trime) ئورنىتىلىۋاتىدۇ…",
            log_deploying: "تولۇق rime-ice لۇغىتى ئورۇنلاشتۇرۇلۇۋاتىدۇ؛ تۇنجى ئېچىش ئۇنى تۈزىدۇ، بىر مىنۇت كېتىشى مۇمكىن…",
            log_ready: "Rime كۇنۇپكا تاختىسى تەييار ۋە سۈكۈت قىلىپ بېكىتىلدى.",
            log_failed: "Rime كۇنۇپكا تاختىسىنى تەڭشەش مەغلۇپ بولدى: {error}",
            log_updating: "Trime / rime-ice يېڭىلاشلىرى تەكشۈرۈلۈۋاتىدۇ…",
            log_updated: "كىرگۈزۈش ئۇسۇلى ۋە لۇغەت يېڭىلاندى.",
        },
        Lang::KkArab => Raw {
            ime_title: "قىتايشا ەنگىزۋ (Rime)",
            ime_desc: "تولىق rime-ice ءسوزدىگى بار كىرىستىرىلگەن Trime، العاشقى ىسكە قوسۋدا ادەپكى پەرناتاقتا بولادى. العاشقى قولدانۋ ءسوزدىكتى قۇراستىرادى جانە ءبىر مينۋت الۋى مۇمكىن.",
            ime_update_btn: "ەنگىزۋ ادىسى مەن ءسوزدىكتى جاڭارتۋ",
            ime_updating: "جاڭارتىلۋدا…",
            ime_ready_hint: "قىتاي پەرناتاقتاسى دايىندالۋدا (تەك العاش رەت)…",
            log_installing: "كىرىستىرىلگەن Rime پەرناتاقتاسى (Trime) ورناتىلۋدا…",
            log_deploying: "تولىق rime-ice ءسوزدىگى ورنالاستىرىلۋدا؛ العاشقى اشۋ ونى قۇراستىرادى جانە ءبىر مينۋت الۋى مۇمكىن…",
            log_ready: "Rime پەرناتاقتاسى دايىن جانە ادەپكى بولىپ ورناتىلدى.",
            log_failed: "Rime پەرناتاقتاسىن ورناتۋ ساتسىز: {error}",
            log_updating: "Trime / rime-ice جاڭارتۋلارى تەكسەرىلۋدە…",
            log_updated: "ەنگىزۋ ادىسى مەن ءسوزدىك جاڭارتىلدى.",
        },
    };
    ImeStrings::from_raw(raw, lang.rtl())
}

pub fn ime_log() -> ImeStrings {
    ime_strings(current())
}
