//! Azerbaijani (Azərbaycan dili) UI strings, manual, Lab and
//! log tables — the 16th interface language. Same raw-table
//! pattern as data_a/data_b/data_c; every field is translated,
//! nothing falls back to English silently.

pub(super) fn az() -> super::RawStrings {
    super::RawStrings {
        nav_apps: "Tətbiqlər",
        nav_install: "APK quraşdır",
        nav_settings: "Parametrlər",
        nav_manual: "Təlimat",
        status_need_deploy: "Quraşdırma lazımdır",
        status_deploying: "Mühit qurulur…",
        status_stopped: "Başladılmayıb",
        status_starting: "Başlayır…",
        status_ready: "Mühit hazırdır",
        status_stopping: "Dayandırılır…",
        hint_no_runtime: "Mühit tapılmadı — yükləyin, ya da runtime.zip faylını DroidNest-in yanına qoyun",
        hint_deploying: "Mühit qurulur, ilk dəfə bir neçə dəqiqə çəkir",
        hint_stopped: "Mühit başlamayıb — Android-i başlat düyməsini basın, ya da istənilən tətbiqi açın",
        hint_starting: "Android başlayır, bir az gözləyin…",
        hint_ready: "Mühit hazırdır — açmaq üçün tətbiqə klikləyin, ya da quraşdırmaq üçün APK atın",
        hint_stopping: "Dayandırılır və proseslər təmizlənir…",
        start_android: "Android-i başlat",
        stop: "Dayandır",
        redetect: "Yenidən yoxla",
        search_apps: "Tətbiqləri axtar",
        refresh_apps: "Tətbiqləri yenilə",
        no_runtime_title: "Hələ mühit yoxdur",
        no_runtime_body: "DroidNest-ə Android mühit paketi lazımdır (təxminən 1,35 GB). Buradan yükləyin — davam etdirilə bilir və yoxlanılır — ya da runtime.zip / runtime qovluğunu DroidNest-in yanına qoyub Yenidən yoxla düyməsini basın.",
        deploying_title: "Mühit qurulur",
        deploying_body: "Sistem obrazı açılır və genişləndirilir. İlk dəfə bir neçə dəqiqə çəkir; sonra özü hazır olur, yenidən başlatmaq lazım deyil.",
        desktop_fallback: "Ana ekran",
        home_screen_sub: "Android ana ekranı",
        no_apps_ready: "Hələ tətbiq siyahısı yoxdur — Tətbiqləri yenilə düyməsini basın",
        no_apps_stopped: "Quraşdırılmış tətbiqlər Android başlayandan sonra burada görünəcək",
        cached_apps_hint: "Keşlənmiş tətbiqlər — birinə toxunun, Android başlayıb onu açsın",
        drop_title: "APK-nı pəncərənin istənilən yerinə atın",
        drop_sub: "Quraşdırmaq üçün buraxın. Lazım olsa Android özü başlayır",
        choose_apk: "APK faylı seç",
        install_tip: "İpucu: 32-bit ARM tətbiqləri (köhnə WeChat versiyaları) 64-bit obrazda çökür — 64-bit APK quraşdırın. Nəticə və xəta səbəbləri jurnalda görünür.",
        drop_overlay: "APK-nı quraşdırmaq üçün buraxın",
        search_settings: "Parametrlərdə axtar",
        sec_runtime: "Mühit və ətraf",
        sec_performance: "Performans və resurslar",
        sec_display: "Ekran",
        sec_lab: "Laboratoriya",
        runtime_status: "Mühitin vəziyyəti",
        runtime_location: "Mühitin yeri",
        runtime_not_found: "Tapılmadı (yükləyin, ya da runtime.zip faylını exe-nin yanına qoyun)",
        runtime_path_desc: "Mühit qovluğunu əl ilə seçin; yadda qalır və növbəti dəfə ilk o istifadə olunur",
        runtime_choose_folder: "Qovluq seç",
        runtime_path_invalid: "Bu qovluq etibarlı mühit deyil (emulator, platform-tools və system-images lazımdır)",
        emu_minimized: "Emulyatoru kiçildilmiş başlat",
        emu_minimized_desc: "Emulyator pəncərəsi kiçildilmiş başlayır; tətbiqə və ya Ana ekrana klikləyəndə açılır",
        gpu_render: "GPU renderi",
        gpu_desc: "host ən sürətlidir; şəkil qaradırsa swangle / software yoxlayın",
        memory: "Yaddaş",
        memory_desc: "Android yenidən başlayandan sonra qüvvəyə minir",
        cores: "CPU nüvələri",
        cores_suffix: " nüvə",
        resolution: "Ölçü (resolution)",
        resolution_desc: "Sıxlıq ölçüyə uyğun dəyişir, mətn oxunaqlı qalır",
        max_font: "Maksimum şrift",
        max_font_desc: "Açılışda Android şrift ölçüsünü maksimuma qoyur, dərhal tətbiq olunur",
        theme_auto: "Avtomatik mövzu dəyişməsi",
        theme_auto_desc: "07:00–19:00 İsti günəş, başqa vaxt Dərin gecə",
        theme: "Mövzu",
        theme_desc_auto: "Avtomatik dəyişmə açıq olanda saata uyğunlaşır",
        theme_desc_manual: "Əl ilə seçim, dərhal tətbiq olunur",
        theme_warm: "İsti günəş",
        theme_dark: "Dərin gecə",
        theme_auto_name: "Avtomatik",
        rerun_onboarding: "Quraşdırmanı yenidən işlət",
        rerun_desc: "İlk açılış bələdçisinə qayıt (dil, mühit, seçimlər)",
        rerun_btn: "Yenidən işlət",
        lab_body: "Magisk bir kliklə root, ortaq qovluq, kamera və mikrofon seçimləri sonrakı versiyada gəlir.",
        language: "Dil",
        language_desc: "İnterfeys dili, dərhal tətbiq olunur",
        runtime_url: "Mühit yükləmə URL-i",
        runtime_url_desc: "Boş = rəsmi GitHub Release. runtime.zip-ə birbaşa keçid də olar",
        download_runtime: "Mühiti yüklə",
        download_runtime_desc: "Təxminən 1,35 GB, davam etdirilə bilir, açılmadan əvvəl yoxlanılır",
        one_click_deploy: "Bir kliklə quraşdırma",
        one_click_deploy_desc: "Exe-nin yanındakı runtime.zip-i aç, yoxdursa yüklə",
        log_show: "Jurnal",
        log_hide: "Jurnalı gizlət",
        ob_welcome_title: "DroidNest-ə xoş gəldiniz",
        ob_welcome_body: "Windows-da Android tətbiqləri, hər biri öz pəncərəsində, Play Store və root daxilində. Bir dəqiqəlik quraşdırma və hazırsınız.",
        ob_runtime_title: "Android mühiti",
        ob_runtime_found: "Mühit hazırdır.",
        ob_runtime_deploying: "Mühit qurulur (sistem obrazı açılır və genişləndirilir). İlk dəfə bir neçə dəqiqə çəkir — gediş aşağıdadır.",
        ob_runtime_missing: "Hələ mühit tapılmadı. Buradan yükləyin, ya da runtime.zip / runtime qovluğunu DroidNest-in yanına qoyub yenidən yoxlayın.",
        ob_options_title: "Seçimlər",
        ob_play: "Play Store",
        ob_play_desc: "Standart olaraq açıqdır, sistem obrazına daxildir.",
        ob_magisk: "Magisk root",
        ob_magisk_desc: "Açılışdan sonra Laboratoriyada qurulur; Magisk içində bir toxunuşla təsdiqləyin.",
        ob_lawnchair: "Lawnchair quraşdır",
        ob_lawnchair_desc: "Açıq mənbəli başlatıcı, quraşdırma zamanı yüklənir, ilk açılışda quraşdırılıb standart edilir.",
        ob_done_title: "Hamısı hazırdır",
        ob_done_body: "Bitir düyməsini basın, Android-i başladın, tətbiqləriniz siyahıda görünəcək.",
        ob_back: "Geri",
        ob_next: "İrəli",
        ob_skip: "Keç",
        ob_finish: "Bitir",
        ob_language_title: "Dilinizi seçin",
        lawnchair_downloading: "Lawnchair yüklənir… {pct}%",
        lawnchair_downloaded: "Lawnchair yükləndi, açılışda quraşdırılır",
        dl_downloading: "Mühit yüklənir… {pct}% · {speed}",
        dl_verifying: "Yükləmə yoxlanılır…",
        dl_failed: "Mühit yükləməsi alınmadı: {error}",
        dl_retry: "Yükləməni təkrarla",
        dl_size: "Mühit paketi: təxminən {size}",
        dl_done_deploying: "Yükləmə yoxlanıldı, açılır…",
        log_runtime_ready: "Mühit hazırdır: {path}",
        log_deploy_failed: "Mühit quraşdırması alınmadı: {error}",
        log_stopped: "Emulyator dayandırıldı, əlaqəli proseslər təmizləndi",
        log_apps_count: "{count} tətbiq (sistem tətbiqləri daxil)",
        log_home_app: "Standart ana tətbiq: {name}",
        log_install_ok: "Quraşdırıldı: {name}",
        log_install_failed: "Quraşdırma alınmadı {name}: {error}",
        log_started_app: "{name} başladıldı (emulyator pəncərəsinə baxın)",
        log_opened_desktop: "Android ana ekranı açıldı (emulyator pəncərəsinə baxın)",
        log_onboarding_done: "Quraşdırma tamamlandı",
        log_lawnchair_ready: "Lawnchair yükləndi, açılışda quraşdırılıb standart olur",
        log_lawnchair_failed: "Lawnchair yükləməsi alınmadı ({error}), açılışda yenidən cəhd olunacaq",
        log_dropped_apk: "Atılan APK: {path}",
        log_cleaning: "Emulyator prosesləri təmizlənir, bitəndə bağlanacaq…",
        log_no_runtime: "Android mühiti tapılmadı: yükləyin, ya da runtime.zip / runtime qovluğunu DroidNest-in yanına qoyun",
        log_found_runtime: "Mühit tapıldı: {path}",
        log_still_no_runtime: "Hələ də mühit yoxdur: yükləyin, ya da runtime.zip faylını DroidNest-in yanına qoyub yenidən cəhd edin",
        log_deploying_start: "Exe-nin yanında mühit paketi tapıldı, qurulur…",
        log_read_apps_failed: "Tətbiq siyahısı oxuna bilmədi: {error}",
    }
}

pub(super) fn lab_az() -> super::lab::RawLabStrings {
    super::lab::RawLabStrings {
        lab_intro: "Eksperimental açarlar. Hər biri həqiqətən işləyir; əksəriyyəti Android-in növbəti başlanğıcında tətbiq olunur.",
        restart_note: "Android növbəti dəfə başlayanda tətbiq olunur.",
        google_env: "Google mühiti",
        google_env_desc: "Açıq: Play Store və Google xidmətləri olan Google Play obrazı. Bağlı: quraşdırılıbsa Google xidmətləri olmayan təmiz AOSP obrazı. Obraz dəyişmək növbəti başlanğıcda Android məlumatlarını silir.",
        magisk: "Magisk root",
        magisk_desc: "Root üçün Magisk ilə yamalanmış ramdisk ilə açılır. Yamama tam avtomatikdir: burada bir klik, Magisk tətbiqində heç bir addım yoxdur. Sonra bu açar root-u açıb-bağlayır.",
        magisk_patch_btn: "Magisk ilə yamala",
        magisk_status_ready: "Yamalanmış ramdisk hazırdır. Root növbəti başlanğıcda tətbiq olunur.",
        magisk_status_missing: "Hələ yamalanmış ramdisk yoxdur. Android-i başladın, sonra Magisk ilə yamala düyməsinə toxunun.",
        magisk_status_off: "Root bağlıdır. Android standart ramdisk ilə açılır.",
        magisk_busy: "İşlənir… jurnala baxın.",
        shared: "Ortaq qovluq",
        shared_desc: "Bu kompüterdəki DroidNestShared qovluğundakı fayllar Android-dəki /sdcard/DroidNestShared ilə hər iki istiqamətdə sinxronlaşır, Android işləyərkən hər bir neçə saniyədən bir.",
        shared_open_btn: "Qovluğu aç",
        shared_sync_btn: "İndi sinxronlaşdır",
        mic: "Mikrofon girişi",
        mic_desc: "Android tətbiqləri bu kompüterin mikrofonundan istifadə edə bilər.",
        audio_out: "Səs çıxışı",
        audio_out_desc: "Android səsi bu kompüterin dinamiklərindən çıxır.",
        camera: "Kamera",
        camera_desc: "Android tətbiqləri üçün kamera mənbəyi, ön və arxa. Standart: kompüter veb-kamerası (webcam0); veb-kamera tapılmasa Emulyasiya olunmuşa keçir. Virtual səhnə 3D otaqdır və resurslarına ehtiyacı var.",
        camera_virtual: "Virtual səhnə",
        camera_webcam: "Kompüter veb-kamerası",
        camera_emulated: "Emulyasiya olunmuş",
        camera_off: "Bağlı",
        vulkan: "Vulkan drayveri",
        vulkan_desc: "Açıq: tətbiqlər kompüterin Vulkan drayverindən istifadə edə bilər. Bağlı: Vulkan söndürülmüş başlayır — Vulkan drayver çökmələri və qara ekran üçün həll.",
        render_quality: "Render keyfiyyəti",
        render_quality_desc: "Dəyişiklikdən sonra başlayan tətbiqlər üçün Android interfeys renderi: Yüksək Skia Vulkan, Balanslı Skia OpenGL, Performans köhnə OpenGL xətti istifadə edir.",
        quality_high: "Yüksək",
        quality_balanced: "Balanslı",
        quality_performance: "Performans",
        log_magisk_downloading: "Rəsmi Magisk tətbiqi yüklənir…",
        log_magisk_installing: "Magisk tətbiqi Android-də quraşdırılır…",
        log_magisk_pushed: "Ramdisk avtomatik yamalanır, toxunmaq lazım deyil…",
        log_magisk_wait_tap: "Avtomatik yamama alınmadı, əl ilə ehtiyat: Magisk-də Quraşdır, sonra Fayl seç və yamala, Download-da boot.img seçin (ramdisk.img yox), sonra Başlat. Gözlənilir…",
        log_magisk_ok: "Magisk ilə yamalanmış ramdisk saxlanıldı. Android-i yenidən başladın, root açıq olacaq.",
        log_magisk_failed: "Magisk yamaması alınmadı: {error}",
        log_magisk_no_ramdisk: "Magisk root açıqdır, amma hələ yamalanmış ramdisk yoxdur, root-suz açılır. Laboratoriyada Magisk ilə yamala istifadə edin.",
        log_magisk_root_verified: "Root təsdiqləndi: {version}",
        log_shared_started: "Ortaq qovluq sinxronlaşır: {path} və /sdcard/DroidNestShared",
        log_shared_synced: "Ortaq qovluq sinxronlaşdı: {up} yuxarı, {down} aşağı.",
        log_shared_failed: "Ortaq qovluq sinxronlaşması alınmadı: {error}",
        log_google_fallback: "Google mühiti bağlıdır, amma təmiz AOSP obrazı quraşdırılmayıb, Google Play obrazı istifadə olunur. Bağlı vəziyyətdən istifadə üçün AOSP obrazı quraşdırın.",
        log_lab_applied: "Laboratoriya parametrləri tətbiq olundu: {what}",
    }
}

pub(super) fn log_az() -> super::log::RawLogStrings {
    super::log::RawLogStrings {
        starting_emulator: "Emulyator başlayır (GPU: {gpu}){wipe}…",
        wipe_suffix: ", ilk işə salma / obraz dəyişikliyi məlumatları sıfırlayır",
        emulator_already: "Emulyator artıq işləyir, idarəetmə götürülür",
        actual_render: "Faktiki render: {render}",
        render_unknown: "Faktiki render mühərriki təsdiqlənə bilmədi",
        software_retry: "GPU {gpu} proqram renderinə keçdi, növbəti mühərriklə yenidən cəhd olunur…",
        software_warning: "Xəbərdarlıq: proqram renderi aktivdir və yavaş hiss olunacaq; Parametrlərdə GPU rejimini dəyişib Android-i yenidən başladın",
        android_ready: "Android hazırdır (GPU: {gpu})",
        gpu_failed: "GPU {gpu} başlaya bilmədi: {error}",
        emulator_failed: "Emulyator başlaya bilmədi: {error}",
        start_cancelled: "Başlanğıc ləğv edildi",
        emulator_exited: "Emulyator prosesi tez çıxdı ({status})",
        log_tail: ", jurnalın sonu:\n{tail}",
        adb_state: "adb vəziyyəti: {state}",
        adb_unauthorized: "adb icazəsizdir: köhnə snapshot/məlumat icazəsiz vəziyyət saxlayır. İcazəni bir dəfə təmir edin, ya da Android məlumatlarını silib yenidən cəhd edin",
        adb_offline: "adb offline ilişib: çox güman köhnə snapshot-da icazəsiz vəziyyət var; Android məlumatlarını silin və ya icazəni təmir edib yenidən cəhd edin",
        boot_timeout: "Android-in açılmasını gözləmək vaxtı bitdi (adb vəziyyəti: {state}), jurnal {path} ünvanındadır",
        no_device: "cihaz yoxdur",
        acore_detected: "Kontaktlar prosesi (android.process.acore) {count} dəfə çökdü, avtomatik düzəldilir…",
        contacts: "kontaktlar",
        telephony: "telefoniya",
        cleared_data: "{label} sistem məlumatları təmizləndi ({package}), təsdiq gözlənilir…",
        clear_failed: "{label} sistem məlumatları təmizlənə bilmədi: {error}",
        acore_fixed: "Kontaktlar prosesinin çökməsi avtomatik düzəldildi, bir daha çıxmayacaq",
        still_crashing: "{label} təmizləndikdən sonra da çökür, növbəti addım cəhd olunur…",
        acore_unfixed: "Kontaktlar prosesi hələ də çökür və avtomatik düzəliş saxlanmadı; Android məlumatlarını silməyi yoxlayın",
        lawnchair_downloading: "Lawnchair yüklənir…",
        lawnchair_dl_failed_fallback: "Lawnchair yükləməsi alınmadı ({error}), hələlik sistem ana ekranı istifadə olunur; Laboratoriyada yenidən cəhd edin",
        lawnchair_installed: "Lawnchair quraşdırıldı",
        lawnchair_install_failed: "Lawnchair quraşdırması alınmadı: {error}",
        lawnchair_default: "Lawnchair standart ana tətbiq edildi",
        lawnchair_default_failed: "Lawnchair quraşdırıldı, amma standart ana tətbiq edilə bilmədi (sistem rədd etdi)",
        lawnchair_incomplete: "Lawnchair yükləməsi bitmədi",
        no_apps: "query-activities heç bir tətbiq qaytarmadı",
        no_launch: "{package} üçün başlanğıc ekranı tapılmadı: {error}",
        start_app_failed: "{package} başlaya bilmədi: {error}",
        open_home_failed: "Ana ekran açıla bilmədi: {error}",
        pm_not_ready: "Paket meneceri hələ hazır deyil: {error}",
        icon_ok: "İkon çıxarıldı: {package}",
        icon_failed: "İkon çıxarma alınmadı: {package} ({error})",
        android_started_lawnchair: "Android başladı, Lawnchair standart ana tətbiq kimi quraşdırılır…",
        emu_window: "Emulyator pəncərəsi: {desc}",
        emu_window_missing: "Xəbərdarlıq: emulyator pəncərəsi yoxlamada tapılmadı",
        emu_minimized_log: "Emulyator pəncərəsi kiçildildi: {desc}",
        topmost_still: "Xəbərdarlıq: təmizlədikdən sonra da topmost hələ aktivdir: {desc}",
        topmost_cleared: "Emulyator pəncərəsinin topmost-u təmizləndi: {desc} (yoxlanıldı topmost=no)",
        window_moved: "Emulyator pəncərəsi ekrana qaytarıldı: {desc} ({x1},{y1}) nöqtəsindən ({x2},{y2}) nöqtəsinə",
        window_desc: "başlıq \"{title}\" pid {pid} exe {exe}",
        exe_unreadable: "oxuna bilmir (icazə)",
        unpacking_runtime: "Mühit açılır ({gb} GB, {path} ünvanına)…",
        unpack_progress: "Mühit açılır… {pct}%",
        unpack_done: "Mühit açıldı",
        runtime_incomplete: "Açıldı, amma mühit natamamdır (emulator/adb yoxdur); runtime.zip natamam ola bilər — yenidən yükləyin",
        expanding: "{name} genişləndirilir ({mb} MB, ilk başlanğıc bir neçə dəqiqə çəkir)…",
        expand_done: "{name} genişləndirildi",
        runtime_unusable: "Quraşdırmadan sonra mühit hələ də istifadə oluna bilmir (sistem obrazı yoxdur?); runtime.zip natamam ola bilər",
        download_resume: "Son mühit yükləməsi bitmədi; davam etdirilə bilər",
        runtime_folder_incomplete: "Mühit qovluğu natamamdır (sistem obrazı yoxdur); yenidən yükləmək onu təmir edə bilər",
        parts_start: "Mühit paketi {gb} GB ({count} hissə), yükləmə başlayır…",
        part_skip: "{name} artıq yüklənib və yoxlanılıb, keçilir",
        merging: "Yükləmə yoxlanıldı, mühit paketi birləşdirilir…",
        deploy_done: "Mühit quraşdırması tamamlandı, quraşdırıcı fayllar təmizləndi",
        err_failed: "{what} alınmadı: {error}",
        err_open: "{what} açıla bilmir: {error}",
        err_create: "{what} yaradıla bilmir: {error}",
        err_read: "{what} oxuna bilmir: {error}",
        err_write: "{what} yazıla bilmir: {error}",
        err_corrupt: "{what} zədələnib: {error}",
        err_not_package: "{what} mühit paketi deyil (içində emulator\\emulator.exe yoxdur)",
        err_incomplete: "Yükləmə natamamdır: {done}/{size} bayt (gediş saxlanıldı, davam üçün yenidən cəhd edin)",
        err_size_mismatch: "Yüklənmiş fayl ölçüsü uyğun gəlmir; silindi, zəhmət olmasa yenidən yükləyin",
        err_empty: "Yükləmə alınmadı: fayl boşdur",
        err_checksum: "Yükləmə yoxlaması alınmadı (SHA-256 uyğun gəlmir); silindi, zəhmət olmasa yenidən yükləyin",
        err_http: "Yükləmə alınmadı: server HTTP {status} qaytardı",
        err_release: "Mühit buraxılış məlumatı alına bilmədi: {error}",
        err_no_asset: "Son buraxılışda mühit paketi (runtime.zip) yoxdur; runtime.zip faylını əl ilə exe-nin yanına qoyun",
        err_too_small: "{what} çox kiçikdir ({size} bayt), tam obraz deyil",
        err_bad_image: "{what} etibarlı ext4 obrazı deyil (magic uyğun gəlmir)",
        err_no_home: "İstifadəçi ev qovluğu tapıla bilmir",
        err_missing_tool: "{what} emulyator mühitində yoxdur",
        err_timeout: "{what} vaxtı bitdi",
        err_icon: "İkon: {error}",
        err_unpack_incomplete: "{what} açılması natamamdır: {done}/{size} bayt; runtime.zip zədələnmiş ola bilər — yenidən yükləyin",
        err_expand_verify: "{what} genişləndirildikdən sonra yoxlama alınmadı: {error} (paket zədələnmiş ola bilər — yenidən yükləyin)",
        err_download_interrupted: "Yükləmə kəsildi (gediş saxlanıldı, davam üçün yenidən cəhd edin): {error}",
    }
}

pub static MANUAL_AZ: &[(&str, &str)] = &[
    (
        "1. DroidNest 30 saniyədə",
        "DroidNest Windows, Linux və macOS üçün Android alt sistemidir: tam Android 14 emulyatorda işləyir, Play Store daxilindədir və root mümkündür. \
         Tətbiqlər yalnız DroidNest-in içində yaşayır və açılır — köhnə emulyatorlardakı kimi iş masasında qısayol yığını yoxdur.\n\n\
         Cəmi üç şey edirsiniz: 1) mühit paketini bir dəfə hazırlayın (yükləyin və ya əl ilə qoyun, 2-ci bölməyə baxın); \
         2) Android-i başlat düyməsini basıb vəziyyətin hazır olmasını gözləyin; 3) açmaq üçün tətbiqə klikləyin, ya da quraşdırmaq üçün APK atın. \
         DroidNest pəncərəsini bağlamaq emulyatoru dayandırır və əlaqəli bütün prosesləri təmizləyir — arxada heç nə işləmir, əl ilə öldürmək lazım deyil.",
    ),
    (
        "2. Quraşdırma və ilk açılış",
        "DroidNest özü tək icra faylıdır (bir neçə MB). Əsl işçi mühit paketidir (təxminən 1,35 GB: emulyator + Android 14 sistem obrazı). Onu iki yolla hazırlayın:\n\n\
         A variantı (tövsiyə olunur): ilk açılışda dilinizi seçin, sonra Android mühiti addımında Mühiti yüklə düyməsini basın. \
         Yükləmə davam etdirilə bilir — yarıda bağlasanız qaldığı yerdən davam edir. Bitəndə bütövlüyü yoxlayır, açır və sistem obrazını özü genişləndirir.\n\n\
         B variantı: runtime.zip-i, ya da açılmış runtime qovluğunu DroidNest icra faylının yanına qoyub Yenidən yoxla düyməsini basın. \
         Mühit qovluğu bir dəfə tapılandan sonra yadda qalır, icra faylını sonra köçürsəniz də itmir; Parametrlər → Mühit və ətraf → Mühitin yeri bölməsində özünüz də seçə bilərsiniz. \
         Köhnə DroidNest-dən gəlirsiniz? Hazırlamağa heç nə yoxdur: köhnə mühit və Android məlumatları tapılıb avtomatik istifadə olunur, quraşdırılmış tətbiqlər qalır.\n\n\
         İlk quraşdırma bir neçə dəqiqə çəkir (3 GB sistem obrazının açılması + genişləndirilməsi). Bu birdəfəlik xərcdir; sonrakı açılışlar bir dəqiqədən az çəkir.\n\n\
         Linux / macOS: Windows mühit paketi orada işləyə bilməz (emulyator binarları fərqlidir), ona görə tətbiqdaxili yükləmə sizin maşınınız üçün Google-un rəsmi emulyatorunu, platform-tools və sistem obrazını gətirir (təxminən 1,9 GB) və eyni mühit qovluğunu yığır. Linux-a KVM lazımdır: /dev/kvm-ə oxuma/yazma icazəniz olmalıdır (adətən: sudo usermod -aG kvm $USER, sonra yenidən daxil olun). Apple Silicon Mac-lər arm64 obrazı, Intel Mac-lər və Linux kompüterləri x86_64 obrazı işlədir. Parametrlər və Android məlumatları ~/.config/droidnest (Linux) və ya ~/Library/Application Support/DroidNest (macOS) içindədir.",
    ),
    (
        "3. Gündəlik istifadə",
        "Başlatmaq: Android-i başlat düyməsini basın, ya da sadəcə istənilən tətbiqə klikləyin (əvvəl Android açılır, sonra tətbiq). Vəziyyət Mühit hazırdır deyəndə \
         Tətbiqlər səhifəsi hər şeyi siyahıya alır — sistem tətbiqləri də (Chrome, Play Store, Parametrlər) əsl adları və əsl ikonları ilə. \
         İlk xana standart başlatıcı Lawnchair-dir (açıq mənbə); Android ana ekranı üçün ona klikləyin.\n\n\
         Tətbiq quraşdırmaq: APK faylını DroidNest pəncərəsinin istənilən yerinə atın, ya da APK quraşdır səhifəsində APK faylı seç istifadə edin. \
         Lazım olsa Android özü başlayır və quraşdırmadan sonra tətbiq siyahısı yenilənir.\n\n\
         Dayandırmaq: Dayandır düyməsini basın, ya da DroidNest pəncərəsini bağlayın. Emulyator, QEMU və adb prosesləri hamısı təmizlənir.\n\n\
         Axtarış: Tətbiqlər səhifəsindəki axtarış qutusu ad və ya paketə görə süzür.\n\n\
         Kompüter klaviaturası ilə yazmaq: Android işləyərkən kiçik daxiletmə zolağı üstdə qalır. Android mətn sahəsinə, sonra zolağa klikləyin və kompüter IME-si ilə yazın (məs. Microsoft Pinyin) — təsdiqlənmiş mətn Android-ə yapışdırılır. Android IME-ləri aparat düymələrini tərtib etmir, ona görə birbaşa Android pəncərəsində yazmaq xam hərflər verir (bu yol oyunlar üçün qalır). Zolaq Parametrlərdə söndürülə bilər.",
    ),
    (
        "4. Mühit paketi: yükləmə, yoxlama, təmir",
        "Yükləmə niyə vaxt aparır: paket GitHub-dan təxminən 1,35 GB-dir. İnterfeys faiz və sürəti göstərir. \
         Şəbəkə kəsilsə, yarımçıq yükləmə saxlanılır və növbəti cəhd sıfırdan başlamaq əvəzinə davam edir.\n\n\
         Yoxlama: yükləmədən sonra DroidNest hər hissəni rəsmi ölçü və SHA-256 ilə yoxlayır. \
         Alınmayan hissə heç vaxt açılmır — yenidən yükləməyiniz istənilir. Açdıqdan sonra mühiti hazır deməzdən əvvəl sistem obrazının tam genişləndiyini də yoxlayır. Yarımçıq quraşdırma açılış xətaları yoxdur.\n\n\
         Xüsusi URL: Parametrlər → Mühit və ətraf → Mühit yükləmə URL-i. Boş rəsmi GitHub Release deməkdir; runtime.zip-ə birbaşa keçid də işləyir.\n\n\
         Təmir: mühit zədələnibsə və ya quraşdırma yarımçıq qalıbsa, növbəti açılış bunu aşkar edib çökmə döngüsü əvəzinə yenidən yükləmə / yenidən yoxlama təklif edir. Əl ilə təmir: exe-nin yanındakı runtime qovluğunu silib yenidən yükləyin.",
    ),
    (
        "5. Parametrlər bələdçisi",
        "Parametrlərin dörd qrupu var; yuxarıdakı axtarış qutusu seçimləri açar sözlə tapır:\n\n\
         Mühit və ətraf: mühit vəziyyəti və yeri, yenidən yoxla, mühiti yüklə, yükləmə URL-i; Emulyatoru kiçildilmiş başlat Android pəncərəsini tətbiqə klikləyənə qədər gizli saxlayır.\n\n\
         Performans və resurslar: GPU renderi (host ən sürətlidir; qara şəkil → swangle/software), yaddaş, CPU nüvələri. Dəyişikliklər Android yenidən başlayandan sonra tətbiq olunur. 4 GB yaddaş yaxşı başlanğıcdır; kompüterinizdə çoxdursa 8 GB verin.\n\n\
         Ekran: ölçü (sıxlıq avtomatik dəyişir, mətn oxunaqlı qalır), maksimum şrift, mövzu (İsti günəş / Dərin gecə / Avtomatik), interfeys dili, quraşdırmanı yenidən işlət.\n\n\
         Laboratoriya: Magisk bir kliklə root və ortaq qovluq kimi eksperimental funksiyalar, sonrakı versiyalarda gəlir.",
    ),
    (
        "6. Mövzular və dillər",
        "Cəmi iki mövzu: İsti günəş (açıq) və Dərin gecə (tünd). Standart olaraq saatınızla dəyişirlər (07:00–19:00 İsti günəş, başqa vaxt Dərin gecə); \
         əl ilə seçmək üçün Parametrlər → Ekran bölməsində avtomatiki bağlayın.\n\n\
         16 interfeys dili: English, 中文， Deutsch, Español, Français, Português, Русский, Italiano, ئۇيغۇرچە, বাংলা, हिन्दी, \
         Bahasa Melayu, Қазақша, قازاقشا, العربية, Azərbaycan dili. Quraşdırmanın 1-ci addımında seçin, ya da istənilən vaxt Parametrlər → Ekran → Dil bölməsində dəyişin; dərhal tətbiq olunur. \
         Ərəb, uyğur və qazax (ərəb əlifbası) sağdan sola yazılır: bütün düzülüş güzgülənir — yan panel sağda, mətn sağa düzülmüş.",
    ),
    (
        "7. Şəkil və performans",
        "Axıcılıq GPU renderinin host (əsl qrafik kartınız) istifadə etməsindən asılıdır. Jurnalın faktiki render sətri GPU-nuzu adlandırırsa (məs. RTX 4060), hər şey qaydasındadır; \
         SwiftShader/lavapipe CPU proqram renderi deməkdir və ləng hiss olunacaq — DroidNest başqa mühərrikləri avtomatik cəhd edir, GPU renderini Parametrlərdə əl ilə də dəyişə bilərsiniz.\n\n\
         Daha yüksək ölçü daha çox GPU istəyir. 1080×1920 standartdır; 720×1280 hələ də kəskin görünür və zəif kompüterlərdə daha axıcı işləyir. \
         Mətn çox kiçikdir? Maksimum şrifti açın — Android şrift ölçüsü hər açılışda maksimuma gedir.\n\n\
         Yavaş açılışlar: aparat sürətləndirməsini yoxlayın. Intel VT-x / AMD SVM BIOS-da açıq olmalı, Windows Hypervisor Platform Windows funksiyalarında aktiv olmalıdır (dəyişəndən sonra yenidən başladın). Sürətləndirməsiz də işləyir, sadəcə bir neçə dəfə yavaş.",
    ),
    (
        "8. Problem həlli: quraşdırılmayan tətbiqlər",
        "Jurnal xəta səbəbini adlandırır; burada uyğunlaşdırın:\n\n\
         INSTALL_FAILED_NO_MATCHING_ABIS: tətbiq yalnız ARM kitabxanaları daşıyır. Obrazda ARM tərcüməsi var, ona görə 64-bit ARM tətbiqləri adətən quraşdırılır; sırf 32-bit ARM tətbiqləri quraşdırıla bilməz — 64-bit versiya tapın.\n\n\
         INSTALL_FAILED_UPDATE_INCOMPATIBLE / imza uyğunsuzluğu: əvvəlcə köhnə versiyanı Android içində silin.\n\n\
         INSTALL_FAILED_VERSION_DOWNGRADE: daha yeni versiya quraşdırılıb; aşağı salmadan əvvəl silin.\n\n\
         INSTALL_FAILED_INSUFFICIENT_STORAGE: Android-də yer qurtarıb — tətbiqləri silin və ya diskdə yer açın.\n\n\
         INSTALL_PARSE_FAILED_NO_CERTIFICATES / INVALID_APK: APK zədələnib və ya natamamdır — təzə nüsxə alın.\n\n\
         Quraşdırılır, amma açılanda çökür: adətən 64-bit obrazda 32-bit kitabxanaları yükləyə bilməyən 32-bit ARM tətbiqidir (köhnə WeChat versiyaları) — 64-bit APK quraşdırın. \
         Bir neçə tətbiq emulyatoru aşkar edib heç yerdə işləməkdən imtina edir; bu məhdudiyyətdir, xəta deyil.",
    ),
    (
        "9. Problem həlli: açılış və bağlantı",
        "Başlayır vəziyyətində ilişib: ilk açılış obrazı genişləndirir və məlumatları ilkinləşdirir, bir neçə dəqiqə normaldır. On dəqiqədən çoxdursa, jurnalı açıb son sətirləri oxuyun və müəllifə göndərin.\n\n\
         adb offline / unauthorized göstərir: adətən köhnə snapshot-dan qalan köhnə icazə vəziyyətidir. DroidNest icazəni açılışdan əvvəl hazırlayır, ona görə USB sazlamasına icazə ver dialoqu emulyatorda heç vaxt çıxmır — onu axtarmağa getməyin. \
         Davamlı offline: mühiti dayandırıb yenidən başladın; son çarə, təzə Android məlumatları üçün %APPDATA%\\DroidNest\\avd qovluğunu silin (tətbiqlər yenidən quraşdırılmalıdır).\n\n\
         Emulyator artıq işləyir / eyni AVD: köhnə proses çıxmayıb. DroidNest-i bağlayın, bir neçə saniyə gözləyib yenidən açın; ya da Tapşırıq menecerində emulator.exe, qemu-system-x86_64.exe və adb.exe-ni bitirin. Köhnə DroidNest-i heç vaxt eyni vaxtda işlətməyin — ikisi də bir Android məlumat dəstini paylaşır və dalaşacaq.\n\n\
         Pəncərə ekran xaricində və ya həmişə üstdədir: DroidNest emulyator pəncərəsini ekrana qaytarır və topmost-u avtomatik təmizləyir. Açılışda gizli saxlamaq üçün Parametrlərdə Emulyatoru kiçildilmiş başlat aktiv edin.",
    ),
    (
        "10. Problem həlli: şəkil, səs, kamera",
        "Qara və ya pozulmuş şəkil: Parametrlər → Performans və resurslar → GPU renderi, swangle sonra software yoxlayın, Android-i yenidən başladın. Çox köhnə GPU drayverləri də buna səbəb olur — istehsalçının saytından yeniləyin.\n\n\
         Səs yoxdur: Windows çıxış cihazının səssiz olmadığını və Android media səsinin sıfır olmadığını yoxlayın. Səs hər iki istiqamətdə işləyir (dinamik + mikrofon); tətbiq səssizlik yazırsa, Android içində mikrofon icazəsini yoxlayın.\n\n\
         Kamera: standart olaraq kompüter veb-kameranız (webcam0), Laboratoriyada qurulur. Veb-kamera tapılmasa emulyasiya olunmuş kameraya keçir. Virtual səhnə Laboratoriyada hələ var, amma otaq resurslarına ehtiyacı var.\n\n\
         Kontaktlar prosesi xətası (android.process.acore dayanmaqda davam edir): DroidNest bunu açılışdan sonra aşkar edib avtomatik təmir edir; əl ilə məlumat təmizləmək lazım deyil.",
    ),
    (
        "11. Məlumatlar və qovluqlar",
        "Android məlumatları (quraşdırılmış tətbiqlər, hesablar, fayllar) %APPDATA%\\DroidNest\\avd içində, parametrlər yanında rust-settings.json faylında, \
         xam emulyator jurnalı isə %APPDATA%\\DroidNest\\emulator.log içindədir. Mühit DroidNest.exe-nin yanındakı runtime qovluğunda oturur.\n\n\
         Ehtiyat nüsxə: avd qovluğunu köçürün, bütün Android məlumatlarının ehtiyatını almısınız. Kompüter dəyişmək: DroidNest.exe, runtime qovluğu və avd qovluğunu birlikdə köçürün.\n\n\
         Silmək: DroidNest.exe və runtime qovluğunu silin; Android məlumatlarını da silmək üçün %APPDATA%\\DroidNest qovluğunu silin. Reyestr qalığı yoxdur, arxa plan xidməti yoxdur.",
    ),
    (
        "12. Kömək almaq",
        "Jurnallar hesabatları faydalı edir: aşağı sağda Jurnalı açıb ekran şəkli çəkin, ya da %APPDATA%\\DroidNest\\emulator.log göndərin. \
         Üç şey deyin: nəyə kliklədiniz, nə gördünüz, nə gözləyirdiniz.\n\n\
         Kanallar: windroid.us.ci saytı, sayyidlan/WinDroid üzərində GitHub Issues və Discord icması (keçid saytın altındadır). \
         DroidNest açıq mənbədir, pulsuzdur və reklamsızdır, müəllifin boş vaxtında saxlanılır — cavablar bir az çəkə bilər.",
    ),
    (
        "13. Magisk root: avtomatik və əl ilə ehtiyat",
        "Avtomatik (normal hal): Android-i başladın, Parametrlər → Laboratoriya açın, Magisk root-u açıb Magisk ilə yamala düyməsinə bir dəfə toxunun. DroidNest rəsmi Magisk tətbiqini yükləyir, quraşdırır və ramdisk-i özü yamalayır — Magisk tətbiqində heç bir addım yoxdur. Jurnal yamalanmış ramdisk-in saxlanıldığını deyəndə Android-i yenidən başladın: root açıqdır və jurnal Magisk versiyasını təsdiqləyir. Laboratoriya açarı sonra root-u açıb-bağlayır; bağlı olanda standart ramdisk açılır.\n\nAvtomatik yamama alınmasa: DroidNest özü əl ilə ehtiyata keçir və Magisk-i açır. Artıq Android-in Download qovluğuna iki fayl qoyub: /sdcard/Download/boot.img və /sdcard/Download/ramdisk.img. Magisk-də Quraşdır → Fayl seç və yamala → boot.img seçin → Başlat toxunun. ramdisk.img SEÇMƏYİN: emulyator ramdisk-i xam sıxılmış arxivdir, açılış obrazı deyil və Magisk onu Unable to unpack boot image xətası ilə rədd edir. boot.img eyni ramdisk-in Magisk yamalaya bilsin deyə açılış obrazı kimi bükülmüş halıdır. Magisk bitirəndə DroidNest magisk_patched-*.img faylını Download-dan özü götürür, yamalanmış ramdisk-i çıxarır və saxlayır — sadəcə Android-i yenidən başladın.\n\nHələ də alınmır? Son jurnal sətirlərini oxuyun: şəbəkə yoxdursa Magisk yükləməsi alınmayıb (onlayn olanda yenidən cəhd edin); Android işləmirsə əvvəl Android-i başladın və Yamala düyməsinə yenidən toxunun. Burada heç nə açılışı poza bilməz: pis yamama saxlanılmadan əvvəl rədd edilir və açarı bağlamaq həmişə standart açılır.\n\nQeyd: Magisk yenidən başlatmağı təklif etsə, Android içində yenidən başlatmayın. DroidNest pəncərəsinə qayıdıb Android-i əl ilə dayandırın, sonra yenidən başladın — root-u qüvvəyə mindirən yenidən başlatma budur.",
    ),
];
