//! v1 db_schema.py ile ayni baslangic gocleri (otomatik uretildi; kaynak: UI_TRANSLATION_SEEDS/RENAMES).

/// (dil, anahtar, deger): yoksa eklenir, varsa dokunulmaz.
pub const UI_SEEDS: &[(&str, &str, &str)] = &[
    ("EN-en", "auth.mustChangePassword", "For security, change the default password (at least 8 characters)."),
    ("ES-es", "auth.mustChangePassword", "Por seguridad, cambie la contraseña predeterminada (al menos 8 caracteres)."),
    ("IT-it", "auth.mustChangePassword", "Per sicurezza, cambia la password predefinita (almeno 8 caratteri)."),
    ("RU-ru", "auth.mustChangePassword", "В целях безопасности смените пароль по умолчанию (не менее 8 символов)."),
];

/// (dil, anahtar, eski varsayilan, yeni): yalniz deger eski varsayilansa degisir.
pub const UI_RENAMES: &[(&str, &str, &str, &str)] = &[
    ("EN-en", "header.appTitle", "Quran Word Root Space", "Quran Root Atlas"),
    ("ES-es", "header.appTitle", "Espacio de Raíces de Palabras del Corán", "Atlas de Raíces del Corán"),
    ("IT-it", "header.appTitle", "Spazio Radici Parole del Corano", "Atlante delle Radici del Corano"),
    ("RU-ru", "header.appTitle", "Пространство Корней Слов Корана", "Атлас корней Корана"),
    ("EN-en", "header.appSubtitle", "3D Semantic Analysis", "3D Root Analysis"),
    ("ES-es", "header.appSubtitle", "Análisis Semántico 3D", "Análisis de Raíces 3D"),
    ("IT-it", "header.appSubtitle", "Analisi Semantica 3D", "Analisi delle Radici 3D"),
    ("RU-ru", "header.appSubtitle", "3D Семантический Анализ", "3D-анализ корней"),
    ("EN-en", "hud.connectionsTitle", "Semantic Connections", "Root Connections"),
    ("ES-es", "hud.connectionsTitle", "Conexiones semánticas", "Conexiones de raíces"),
    ("IT-it", "hud.connectionsTitle", "Connessioni semantiche", "Connessioni delle radici"),
    ("RU-ru", "hud.connectionsTitle", "Семантические связи", "Связи корней"),
    ("EN-en", "portrait.desc", "Quran Word Root Space works only in landscape mode. Please rotate your device.", "Quran Root Atlas works only in landscape mode. Please rotate your device."),
    ("ES-es", "portrait.desc", "El Espacio de Raíces del Corán solo funciona en modo horizontal. Por favor, gira tu dispositivo.", "El Atlas de Raíces del Corán solo funciona en modo horizontal. Por favor, gira tu dispositivo."),
    ("IT-it", "portrait.desc", "Lo Spazio delle Radici del Corano funziona solo in modalità orizzontale. Si prega di ruotare il dispositivo.", "L'Atlante delle Radici del Corano funziona solo in modalità orizzontale. Si prega di ruotare il dispositivo."),
    ("RU-ru", "portrait.desc", "Пространство корней слов Корана работает только в альбомном режиме. Пожалуйста, поверните устройство.", "Атлас корней Корана работает только в альбомном режиме. Пожалуйста, поверните устройство."),
];
