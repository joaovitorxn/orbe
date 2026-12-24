//! As tabelas. Cada entrada tem as seis colunas (pt-BR, en, es, ja, ko, zh-CN):
//! faltar uma nao compila, e um parametro mal escrito tambem nao.
//! Os nomes de jogos, de launchers e "Orbe" nunca se traduzem.

use super::lang;

/// Uma entrada, para os testes e a folha de revisao.
#[cfg_attr(not(test), allow(dead_code))]
pub struct Entry {
    pub key: &'static str,
    pub context: &'static str,
    pub params: &'static [&'static str],
    pub text: [&'static str; 6],
}

pub const OWN_NAMES: [&str; 6] = [
    "Português (Brasil)",
    "English",
    "Español",
    "日本語",
    "한국어",
    "简体中文",
];

macro_rules! texts {
    ($($name:ident, $context:literal:
        [$pt:literal, $en:literal, $es:literal, $ja:literal, $ko:literal, $zh:literal $(,)?];)+) => {
        $(
            pub fn $name() -> &'static str {
                [$pt, $en, $es, $ja, $ko, $zh][lang() as usize]
            }
        )+
        #[cfg(test)]
        pub const TEXTS: &[Entry] = &[$(Entry {
            key: stringify!($name),
            context: $context,
            params: &[],
            text: [$pt, $en, $es, $ja, $ko, $zh],
        }),+];
    };
}

macro_rules! templates {
    ($($name:ident($($p:ident),+), $context:literal:
        [$pt:literal, $en:literal, $es:literal, $ja:literal, $ko:literal, $zh:literal $(,)?];)+) => {
        $(
            pub fn $name($($p: impl std::fmt::Display),+) -> String {
                match lang() {
                    super::Lang::Pt => format!($pt),
                    super::Lang::En => format!($en),
                    super::Lang::Es => format!($es),
                    super::Lang::Ja => format!($ja),
                    super::Lang::Ko => format!($ko),
                    super::Lang::Zh => format!($zh),
                }
            }
        )+
        #[cfg(test)]
        pub const TEMPLATES: &[Entry] = &[$(Entry {
            key: stringify!($name),
            context: $context,
            params: &[$(stringify!($p)),+],
            text: [$pt, $en, $es, $ja, $ko, $zh],
        }),+];
    };
}

texts! {
    // Seccoes e ecras
    home, "screen name": ["Início", "Home", "Inicio", "ホーム", "홈", "主页"];
    library, "screen / settings tab": ["Biblioteca", "Library", "Biblioteca", "ライブラリ", "라이브러리", "游戏库"];
    launchers, "screen name": ["Launchers", "Launchers", "Launchers", "ランチャー", "런처", "启动器"];
    settings, "screen name": ["Ajustes", "Settings", "Ajustes", "設定", "설정", "设置"];
    search_hub, "top selector: search section": ["Busca", "Search", "Búsqueda", "検索", "검색", "搜索"];
    general, "settings tab": ["Geral", "General", "General", "一般", "일반", "通用"];
    sound, "settings tab; command word": ["Som", "Sound", "Sonido", "サウンド", "사운드", "声音"];
    visual, "settings tab": ["Visual", "Display", "Visual", "表示", "화면", "画面"];
    controls, "settings tab": ["Controles", "Controls", "Controles", "操作", "조작", "操作"];

    // Comandos (barra de baixo e botoes)
    enter, "verb: enter Orbe": ["Entrar", "Start", "Entrar", "はじめる", "시작", "进入"];
    open, "verb": ["Abrir", "Open", "Abrir", "開く", "열기", "打开"];
    select, "verb": ["Selecionar", "Select", "Elegir", "選択", "선택", "选择"];
    back, "verb / button": ["Voltar", "Back", "Volver", "戻る", "뒤로", "返回"];
    quit, "verb / menu": ["Sair", "Quit", "Salir", "終了", "종료", "退出"];
    sort, "verb": ["Ordenar", "Sort", "Ordenar", "並べ替え", "정렬", "排序"];
    search, "verb / title": ["Buscar", "Search", "Buscar", "検索", "검색", "搜索"];
    next_item, "verb: next notice or page": ["Próximo", "Next", "Siguiente", "次へ", "다음", "下一个"];
    details, "verb": ["Detalhes", "Details", "Detalles", "詳細", "상세 정보", "详情"];
    play, "button": ["Jogar", "Play", "Jugar", "プレイ", "플레이", "开始游戏"];
    advance, "verb: next setup step": ["Avançar", "Next", "Siguiente", "次へ", "다음", "下一步"];
    change, "verb": ["Mudar", "Change", "Cambiar", "変更", "변경", "更改"];
    scan_verb, "verb / tab: look for launchers": ["Procurar jogos", "Scan games", "Buscar juegos", "ゲーム検索", "게임 검색", "扫描游戏"];
    restore, "verb": ["Restaurar", "Restore", "Restaurar", "リセット", "복원", "恢复"];
    edit, "verb": ["Editar", "Edit", "Editar", "編集", "편집", "编辑"];
    close, "verb": ["Fechar", "Close", "Cerrar", "閉じる", "닫기", "关闭"];
    confirm, "verb": ["Confirmar", "Confirm", "Confirmar", "決定", "확인", "确认"];
    cancel, "verb / button": ["Cancelar", "Cancel", "Cancelar", "キャンセル", "취소", "取消"];
    stop, "verb / button": ["Parar", "Stop", "Detener", "停止", "중지", "停止"];
    type_verb, "verb: type a letter": ["Digitar", "Type", "Escribir", "入力", "입력", "输入"];
    erase, "verb / key": ["Apagar", "Delete", "Borrar", "削除", "삭제", "删除"];
    shift, "verb: capital letters": ["Maiúsculas", "Shift", "Mayús", "大文字", "대문자", "大写"];
    accents, "verb: accented letters": ["Acentos", "Accents", "Acentos", "アクセント", "악센트", "重音字母"];
    mute, "verb": ["Silenciar", "Mute", "Silenciar", "ミュート", "음소거", "静音"];
    unmute, "verb": ["Ativar som", "Unmute", "Activar sonido", "ミュート解除", "음소거 해제", "取消静音"];
    write, "verb: open on-screen keyboard": ["Escrever", "Type", "Escribir", "入力", "입력", "输入"];
    clear, "verb": ["Limpar", "Clear", "Limpiar", "消去", "지우기", "清除"];
    clear_search, "button: empty search": ["Limpar busca", "Clear search", "Borrar búsqueda", "検索をクリア", "검색 지우기", "清除搜索"];
    see_all, "button: empty filter": ["Ver todos", "Show all", "Ver todos", "すべて表示", "모두 보기", "查看全部"];
    space, "key name": ["Espaço", "Space", "Espacio", "スペース", "스페이스", "空格"];
    ok, "button": ["OK", "OK", "OK", "OK", "확인", "确定"];
    tab_hint, "command: side tab": ["Aba", "Tab", "Pestaña", "タブ", "탭", "标签页"];
    section_hint, "command: top section": ["Seção", "Section", "Sección", "セクション", "섹션", "栏目"];

    // Frases de contexto
    back_home_desc, "context": ["Voltar ao Início.", "Return to Home.", "Volver al Inicio.", "ホームに戻る。", "홈으로 돌아가기.", "返回主页。"];
    open_library_desc, "context": ["Abrir a biblioteca.", "Open the library.", "Abrir la biblioteca.", "ライブラリを開く。", "라이브러리 열기.", "打开游戏库。"];
    open_launchers_desc, "context": ["Abrir os launchers.", "Open the launchers.", "Abrir los launchers.", "ランチャーを開く。", "런처 열기.", "打开启动器。"];
    search_game_desc, "context": ["Buscar um jogo.", "Search for a game.", "Buscar un juego.", "ゲームを検索。", "게임 검색.", "搜索游戏。"];
    open_settings_desc, "context": ["Abrir os ajustes.", "Open the settings.", "Abrir los ajustes.", "設定を開く。", "설정 열기.", "打开设置。"];
    change_avatar_desc, "context": ["Mudar o avatar.", "Change your avatar.", "Cambiar el avatar.", "アバターを変更。", "아바타 변경.", "更换头像。"];
    enter_desc, "context": ["Entrar no Orbe.", "Start Orbe.", "Entrar en Orbe.", "Orbeをはじめる。", "Orbe 시작.", "进入 Orbe。"];
    sound_toggle_desc, "context": ["Ligar ou desligar o som.", "Turn sound on or off.", "Activar o desactivar el sonido.", "サウンドのオン・オフ。", "사운드 켜기 또는 끄기.", "开启或关闭声音。"];
    next_notice_desc, "context": ["Próximo aviso.", "Next notice.", "Siguiente aviso.", "次のお知らせ。", "다음 알림.", "下一条通知。"];
    see_notices_desc, "context": ["Ver os avisos.", "View notices.", "Ver los avisos.", "お知らせを見る。", "알림 보기.", "查看通知。"];
    quit_desc, "context": ["Sair do Orbe.", "Quit Orbe.", "Salir de Orbe.", "Orbeを終了。", "Orbe 종료.", "退出 Orbe。"];
    show_all_desc, "context": ["Mostrar todos os jogos.", "Show all games.", "Mostrar todos los juegos.", "すべてのゲームを表示。", "모든 게임 표시.", "显示全部游戏。"];
    show_favorites_desc, "context": ["Mostrar os favoritos.", "Show favorites.", "Mostrar los favoritos.", "お気に入りを表示。", "즐겨찾기 표시.", "显示收藏。"];
    show_list_desc, "context": ["Mostrar em lista.", "Show as a list.", "Mostrar como lista.", "リストで表示。", "목록으로 보기.", "以列表显示。"];
    show_covers_desc, "context": ["Mostrar em capas.", "Show as covers.", "Mostrar como portadas.", "カバーで表示。", "커버로 보기.", "以封面显示。"];
    scan_desc, "context": ["Procurar launchers neste PC.", "Scan this PC for launchers.", "Buscar launchers en este PC.", "このPCのランチャーを検索。", "이 PC에서 런처 검색.", "在此电脑上查找启动器。"];
    previous_games_desc, "context": ["Jogos anteriores.", "Previous games.", "Juegos anteriores.", "前のゲーム。", "이전 게임.", "上一组游戏。"];
    next_games_desc, "context": ["Próximos jogos.", "Next games.", "Siguientes juegos.", "次のゲーム。", "다음 게임.", "下一组游戏。"];
    see_details_short, "context: game": ["Ver detalhes.", "View details.", "Ver detalles.", "詳細を見る。", "상세 정보 보기.", "查看详情。"];
    feature_short, "context: feature a game": ["Destacar.", "Feature it.", "Destacar.", "注目表示。", "추천 표시.", "展示。"];
    back_desc, "context": ["Voltar.", "Go back.", "Volver.", "戻る。", "뒤로 가기.", "返回。"];
    change_launcher_desc, "context": ["Trocar o launcher.", "Switch launcher.", "Cambiar de launcher.", "ランチャーを切り替え。", "런처 전환.", "切换启动器。"];
    mark_favorite_desc, "context": ["Marcar como favorito.", "Mark as favorite.", "Marcar como favorito.", "お気に入りに登録。", "즐겨찾기에 추가.", "添加到收藏。"];
    hide_desc, "context": ["Ocultar da biblioteca.", "Hide from the library.", "Ocultar de la biblioteca.", "ライブラリで非表示にする。", "라이브러리에서 숨기기.", "从游戏库隐藏。"];
    type_confirm_desc, "context": ["Escreva e confirme.", "Type and confirm.", "Escribe y confirma.", "入力して決定。", "입력 후 확인.", "输入后确认。"];
    confirm_desc, "context": ["Confirmar.", "Confirm.", "Confirmar.", "決定。", "확인.", "确认。"];
    stop_timer_desc, "context": ["Parar de contar o tempo.", "Stop tracking time.", "Dejar de contar el tiempo.", "プレイ時間の記録を停止。", "플레이 시간 기록 중지.", "停止计时。"];
    type_key_desc, "context": ["Digitar.", "Type.", "Escribir.", "入力。", "입력.", "输入。"];
    shift_desc, "context": ["Maiúsculas.", "Capital letters.", "Mayúsculas.", "大文字。", "대문자.", "大写字母。"];
    accents_desc, "context": ["Letras com acento.", "Accented letters.", "Letras con acento.", "アクセント付き文字。", "악센트 문자.", "带重音的字母。"];
    space_desc, "context": ["Espaço.", "Space.", "Espacio.", "スペース。", "스페이스.", "空格。"];
    erase_desc, "context": ["Apagar.", "Delete.", "Borrar.", "削除。", "삭제.", "删除。"];
    write_name_desc, "context": ["Escreva o seu nome.", "Type your name.", "Escribe tu nombre.", "名前を入力。", "이름 입력.", "输入你的名字。"];
    light_desc, "context": ["Janelas claras.", "Light windows.", "Ventanas claras.", "明るいウィンドウ。", "밝은 창.", "浅色窗口。"];
    dark_desc, "context": ["Janelas escuras.", "Dark windows.", "Ventanas oscuras.", "暗いウィンドウ。", "어두운 창.", "深色窗口。"];
    auto_mode_desc, "context": ["Como o Windows estiver.", "Follows Windows.", "Según Windows.", "Windowsに合わせる。", "Windows 설정 따름.", "跟随 Windows。"];
    cancel_desc, "context": ["Cancelar.", "Cancel.", "Cancelar.", "キャンセル。", "취소.", "取消。"];
    scanning_desc, "context": ["Procurando launchers.", "Scanning for launchers.", "Buscando launchers.", "ランチャーを検索中。", "런처를 검색하는 중.", "正在查找启动器。"];
    loading_desc, "context": ["Carregando a biblioteca.", "Loading the library.", "Cargando la biblioteca.", "ライブラリを読み込み中。", "라이브러리 불러오는 중.", "正在载入游戏库。"];
    general_desc, "settings tab context": ["Opções gerais.", "General options.", "Opciones generales.", "一般設定。", "일반 설정.", "通用选项。"];
    library_options_desc, "settings tab context": ["Opções da biblioteca.", "Library options.", "Opciones de la biblioteca.", "ライブラリの設定。", "라이브러리 설정.", "游戏库选项。"];
    sound_options_desc, "settings tab context": ["Opções de som.", "Sound options.", "Opciones de sonido.", "サウンドの設定。", "사운드 설정.", "声音选项。"];
    visual_options_desc, "settings tab context": ["Opções visuais.", "Display options.", "Opciones visuales.", "表示の設定。", "화면 설정.", "画面选项。"];
    controls_desc, "settings tab context": ["Teclado e controle.", "Keyboard and controller.", "Teclado y mando.", "キーボードとコントローラー。", "키보드와 컨트롤러.", "键盘与手柄。"];

    // Entrada e Inicio
    sound_on, "login tab": ["Som ligado", "Sound on", "Con sonido", "サウンド オン", "사운드 켬", "声音：开"];
    sound_off, "login tab": ["Som desligado", "Sound off", "Sin sonido", "サウンド オフ", "사운드 끔", "声音：关"];
    member_data, "login window title": ["Dados do membro", "Member info", "Datos del jugador", "メンバー情報", "플레이어 정보", "玩家信息"];
    games, "label / button": ["Jogos", "Games", "Juegos", "ゲーム", "게임", "游戏"];
    no_session, "game never played here": ["Nenhuma sessão", "Not played yet", "Aún sin jugar", "プレイ記録なし", "플레이 기록 없음", "暂无游玩记录"];
    all, "tab: everything": ["Todos", "All", "Todos", "すべて", "전체", "全部"];
    favorites, "library filter": ["Favoritos", "Favorites", "Favoritos", "お気に入り", "즐겨찾기", "收藏"];
    repeated, "library filter: games on two launchers": ["Repetidos", "Duplicates", "Repetidos", "重複", "중복", "重复"];
    hidden_filter, "library filter": ["Ocultos", "Hidden", "Ocultos", "非表示", "숨김", "已隐藏"];
    list_view, "view as list": ["Lista", "List", "Lista", "リスト", "목록", "列表"];
    covers_view, "view as covers": ["Capas", "Covers", "Portadas", "カバー", "커버", "封面"];

    // Biblioteca e detalhes
    nothing_found, "empty search": ["Nada encontrado", "No results", "Sin resultados", "見つかりません", "결과 없음", "没有结果"];
    looking_games, "empty list while scanning": ["Procurando jogos…", "Looking for games…", "Buscando juegos…", "ゲームを検索中…", "게임 검색 중…", "正在查找游戏…"];
    no_games, "empty list": ["Nenhum jogo", "No games", "No hay juegos", "ゲームがありません", "게임이 없습니다", "没有游戏"];
    all_launchers_hidden, "empty state": ["Todos os launchers estão ocultos", "All launchers are hidden", "Todos los launchers están ocultos", "ランチャーはすべて非表示です", "모든 런처가 숨겨져 있습니다", "所有启动器均已隐藏"];
    recents, "sort order": ["Recentes", "Recent", "Recientes", "最近", "최근", "最近"];
    name, "sort order / field / column": ["Nome", "Name", "Nombre", "名前", "이름", "名称"];
    hours_label, "sort order / column": ["Horas", "Hours", "Horas", "時間", "시간", "时长"];
    game_column, "table column": ["Jogo", "Game", "Juego", "ゲーム", "게임", "游戏"];
    launcher_label, "table column / detail row": ["Launcher", "Launcher", "Launcher", "ランチャー", "런처", "启动器"];
    last_session_label, "detail row": ["Última sessão", "Last played", "Última sesión", "前回プレイ", "최근 플레이", "上次游玩"];
    size_label, "detail row": ["Tamanho", "Size", "Tamaño", "サイズ", "크기", "大小"];
    favorite, "detail row": ["Favorito", "Favorite", "Favorito", "お気に入り", "즐겨찾기", "收藏"];
    hide, "detail row": ["Ocultar", "Hide", "Ocultar", "非表示", "숨기기", "隐藏"];
    none_yet, "detail: never played": ["Nenhuma", "Never", "Nunca", "なし", "없음", "无"];
    yes, "value": ["Sim", "Yes", "Sí", "はい", "예", "是"];
    no, "value": ["Não", "No", "No", "いいえ", "아니요", "否"];

    // Janelas
    quit_question, "dialog": ["Sair do Orbe?", "Quit Orbe?", "¿Salir de Orbe?", "Orbeを終了しますか？", "Orbe를 종료하시겠습니까?", "要退出 Orbe 吗？"];
    stay, "dialog button": ["Ficar", "Stay", "Quedarse", "戻る", "돌아가기", "继续使用"];
    stop_question, "dialog": ["Parar de contar o tempo?", "Stop tracking time?", "¿Dejar de contar el tiempo?", "時間の記録を停止しますか？", "시간 기록을 중지하시겠습니까?", "要停止计时吗？"];
    keep_going, "dialog button": ["Continuar", "Continue", "Continuar", "続ける", "계속", "继续"];
    reset_question, "dialog": ["Restaurar os ajustes?", "Restore default settings?", "¿Restaurar los ajustes?", "設定をリセットしますか？", "기본 설정을 복원하시겠습니까?", "要恢复默认设置吗？"];
    notices_title, "window title": ["Avisos", "Notices", "Avisos", "お知らせ", "알림", "通知"];
    playing, "window title": ["Em jogo", "Now playing", "En juego", "プレイ中", "플레이 중", "游戏中"];
    opening, "playing window, before start": ["Abrindo…", "Starting…", "Abriendo…", "起動中…", "실행 중…", "启动中…"];
    your_name, "setup title": ["Seu nome", "Your name", "Tu nombre", "あなたの名前", "내 이름", "你的名字"];
    player, "default player name": ["Jogador", "Player", "Jugador", "プレイヤー", "플레이어", "玩家"];
    your_avatar, "setup title": ["Seu avatar", "Your avatar", "Tu avatar", "アバター", "내 아바타", "你的头像"];
    your_theme, "setup title": ["Seu tema", "Your theme", "Tu tema", "テーマ", "내 테마", "你的主题"];
    language, "setup title / settings row and group": ["Idioma", "Language", "Idioma", "言語", "언어", "语言"];
    language_desc, "context": ["Idioma do Orbe.", "Orbe's language.", "Idioma de Orbe.", "Orbeの表示言語。", "Orbe 표시 언어.", "Orbe 的显示语言。"];
    scan_again, "button": ["Procurar de novo", "Scan again", "Buscar otra vez", "再スキャン", "다시 스캔", "重新扫描"];
    no_launcher_found, "setup, nothing installed": ["Nenhum launcher encontrado", "No launchers found", "No se encontraron launchers", "ランチャーが見つかりません", "런처를 찾을 수 없습니다", "未找到启动器"];
    no_launcher_found_sentence, "launchers screen, empty": ["Nenhum launcher encontrado", "No launchers found", "No se encontraron launchers", "ランチャーが見つかりません", "런처를 찾을 수 없습니다", "未找到启动器"];
    scanning_ellipsis, "launchers screen": ["Procurando…", "Scanning…", "Buscando…", "検索中…", "검색 중…", "正在查找…"];
    finding_launchers, "scan band": ["Procurando launchers…", "Looking for launchers…", "Buscando launchers…", "ランチャーを検索中…", "런처 검색 중…", "正在查找启动器…"];
    finding_launchers_title, "setup scan title": ["Procurando launchers", "Looking for launchers", "Buscando launchers", "ランチャーを検索中", "런처 검색 중", "正在查找启动器"];
    loading_library, "login band": ["Carregando a biblioteca…", "Loading your library…", "Cargando la biblioteca…", "ライブラリを読み込み中…", "라이브러리 불러오는 중…", "正在载入游戏库…"];
    reading_libraries, "login band": ["Lendo as bibliotecas…", "Reading your libraries…", "Leyendo las bibliotecas…", "各ライブラリを確認中…", "라이브러리 확인 중…", "正在读取游戏库…"];
    reading_pc, "setup scan band": ["Lendo o PC…", "Scanning your PC…", "Analizando el PC…", "PCをスキャン中…", "PC 검색 중…", "正在扫描电脑…"];
    no_games_found, "notice": ["Nenhum jogo encontrado", "No games found", "No se encontraron juegos", "ゲームが見つかりません", "게임을 찾을 수 없습니다", "未找到游戏"];
    session_saved, "toast": ["Sessão registrada", "Session recorded", "Sesión registrada", "プレイ時間を記録しました", "플레이 시간이 기록되었습니다", "已记录游玩时间"];
    settings_restored, "toast": ["Ajustes restaurados", "Settings restored", "Ajustes restaurados", "設定をリセットしました", "기본 설정이 복원되었습니다", "已恢复默认设置"];
    autostart_refused, "error dialog": ["O Windows não deixou mudar a inicialização.", "Windows did not allow the startup change.", "Windows no permitió cambiar el inicio.", "スタートアップ設定を変更できませんでした。", "Windows에서 시작 설정 변경을 허용하지 않았습니다.", "Windows 不允许更改开机启动。"];
    no_data_folder, "storage problem": ["sem pasta de dados", "no data folder", "no hay carpeta de datos", "データフォルダーがありません", "데이터 폴더 없음", "没有数据文件夹"];
    storage_access, "storage problem": ["erro ao acessar a pasta de dados", "could not access the data folder", "no se pudo acceder a la carpeta de datos", "データフォルダーにアクセスできません", "데이터 폴더에 접근할 수 없음", "无法访问数据文件夹"];
    storage_database, "storage problem": ["erro no banco de dados", "database error", "error en la base de datos", "データベースのエラー", "데이터베이스 오류", "数据库错误"];
    storage_newer, "storage problem": ["o banco de dados foi criado por uma versão mais nova", "the database was created by a newer version", "la base de datos es de una versión más nueva", "データベースは新しいバージョンで作成されています", "더 새로운 버전에서 만든 데이터베이스", "数据库由更新的版本创建"];
    storage_backup, "storage problem": ["a cópia de segurança não pôde ser conferida", "the backup could not be verified", "no se pudo verificar la copia de seguridad", "バックアップを確認できません", "백업을 확인할 수 없음", "无法校验备份"];

    // Ajustes: grupos
    profile_group, "settings group": ["Perfil", "Profile", "Perfil", "プロフィール", "프로필", "个人资料"];
    startup_group, "settings group": ["Inicialização", "Startup", "Arranque", "起動", "시작", "启动"];
    ingame_group, "settings group": ["Durante o jogo", "While playing", "Durante el juego", "プレイ中", "게임 중", "游戏中"];
    program_group, "settings group": ["Programa", "Application", "Aplicación", "アプリ", "프로그램", "程序"];
    view_group, "settings group": ["Exibição", "View", "Vista", "表示", "보기", "显示"];
    games_group, "settings group": ["Jogos", "Games", "Juegos", "ゲーム", "게임", "游戏"];
    music_group, "settings group": ["Música", "Music", "Música", "BGM", "음악", "音乐"];
    effects_group, "settings group": ["Efeitos", "Effects", "Efectos", "効果音", "효과음", "音效"];
    appearance_group, "settings group": ["Aparência", "Appearance", "Apariencia", "外観", "모양", "外观"];
    screen_group, "settings group": ["Tela", "Screen", "Pantalla", "画面", "디스플레이", "屏幕"];
    controller_group, "settings group": ["Controle", "Controller", "Mando", "コントローラー", "컨트롤러", "手柄"];
    buttons_group, "settings group": ["Botões", "Buttons", "Botones", "ボタン", "버튼", "按键"];

    // Ajustes: linhas
    autostart, "setting": ["Abrir com o Windows", "Start with Windows", "Abrir con Windows", "Windows起動時に開く", "Windows 시작 시 실행", "开机时启动"];
    autostart_desc, "context": ["Abrir junto com o Windows.", "Open when Windows starts.", "Abrir al iniciar Windows.", "Windowsと同時に起動。", "Windows와 함께 실행.", "随 Windows 一起启动。"];
    start_at, "setting": ["Começar em", "Start on", "Empezar en", "開始画面", "시작 화면", "启动页面"];
    start_at_desc, "context": ["Primeira tela ao abrir.", "First screen when Orbe opens.", "Primera pantalla al abrir.", "起動時の最初の画面。", "실행 시 첫 화면.", "打开后的首个画面。"];
    on_launch, "setting": ["Ao abrir um jogo", "When a game opens", "Al abrir un juego", "ゲーム起動時", "게임 실행 시", "游戏启动时"];
    on_launch_desc, "context": ["Ação quando o jogo abre.", "What to do when a game opens.", "Qué hacer al abrirse el juego.", "ゲーム起動時の動作。", "게임이 실행될 때 할 일.", "游戏启动后的操作。"];
    on_exit, "setting": ["Ao fechar o jogo", "When the game closes", "Al cerrar el juego", "ゲーム終了時", "게임 종료 시", "游戏关闭时"];
    on_exit_desc, "context": ["Ação quando o jogo fecha.", "What to do when a game closes.", "Qué hacer al cerrarse el juego.", "ゲーム終了時の動作。", "게임이 종료될 때 할 일.", "游戏关闭后的操作。"];
    close_to_tray, "setting": ["Fechar para a bandeja", "Close to tray", "Cerrar a la bandeja", "閉じたらトレイに格納", "닫으면 트레이로", "关闭到托盘"];
    close_to_tray_desc, "context": ["Ficar na bandeja ao fechar.", "Keep in tray when closed.", "Al cerrar, va a la bandeja.", "閉じてもトレイに残ります。", "닫아도 트레이에 남습니다.", "关闭后留在系统托盘。"];
    closing_title, "setup title": ["Ao fechar o Orbe", "When you close Orbe", "Al cerrar Orbe", "Orbeを閉じるとき", "Orbe를 닫을 때", "关闭 Orbe 时"];
    closing_tray, "setup choice": ["Ficar na bandeja", "Keep in tray", "Seguir en la bandeja", "トレイに残す", "트레이에 유지", "留在托盘"];
    closing_tray_hint, "setup, under the choices": ["O Orbe continua aberto junto ao relógio.", "Orbe keeps running next to the clock.", "Orbe sigue abierto junto al reloj.", "Orbeは時計の横で動き続けます。", "Orbe는 시계 옆에서 계속 실행됩니다.", "Orbe 会在时钟旁继续运行。"];
    closing_quit_hint, "setup, under the choices": ["Fechar a janela encerra o Orbe.", "Closing the window quits Orbe.", "Cerrar la ventana sale de Orbe.", "ウィンドウを閉じると終了します。", "창을 닫으면 Orbe가 종료됩니다.", "关闭窗口即退出 Orbe。"];
    tray_open, "tray menu": ["Abrir o Orbe", "Open Orbe", "Abrir Orbe", "Orbeを開く", "Orbe 열기", "打开 Orbe"];
    confirm_quit, "setting": ["Confirmar ao sair", "Confirm on quit", "Confirmar al salir", "終了時に確認", "종료 시 확인", "退出时确认"];
    confirm_quit_desc, "context": ["Perguntar antes de sair.", "Ask before quitting.", "Preguntar antes de salir.", "終了前に確認する。", "종료하기 전에 묻기.", "退出前询问。"];
    clock, "setting": ["Relógio", "Clock", "Reloj", "時計", "시계", "时钟"];
    clock_desc, "context": ["Formato das horas.", "Time format.", "Formato de la hora.", "時刻の表示形式。", "시간 표시 형식.", "时间格式。"];
    layout, "setting": ["Ver como", "View as", "Ver como", "表示形式", "보기 방식", "查看方式"];
    layout_desc, "context": ["Lista ou capas.", "List or covers.", "Lista o portadas.", "リストかカバー。", "목록 또는 커버.", "列表或封面。"];
    order, "setting": ["Ordem", "Order", "Orden", "並び順", "정렬 순서", "排序"];
    order_desc, "context": ["Ordem dos jogos.", "Game order.", "Orden de los juegos.", "ゲームの並び順。", "게임 정렬 순서.", "游戏排序方式。"];
    join, "setting": ["Juntar repetidos", "Merge duplicates", "Unir repetidos", "重複をまとめる", "중복 합치기", "合并重复项"];
    join_desc, "context": ["Um só item por jogo repetido.", "One entry per duplicate game.", "Una sola entrada por juego.", "同じゲームは1件にまとめる。", "같은 게임은 하나로 표시.", "同一游戏只显示一项。"];
    preferred, "setting": ["Launcher preferido", "Preferred launcher", "Launcher preferido", "優先ランチャー", "선호 런처", "首选启动器"];
    preferred_desc, "context": ["Para os jogos repetidos.", "For duplicate games.", "Para juegos repetidos.", "重複ゲームで使用。", "중복 게임에 사용.", "用于重复的游戏。"];
    hidden_games, "setting": ["Jogos ocultos", "Hidden games", "Juegos ocultos", "非表示ゲーム", "숨긴 게임", "隐藏游戏"];
    hidden_games_desc, "context": ["Exibir ou não os ocultos.", "Show or hide hidden games.", "Mostrar u ocultar esos juegos.", "非表示ゲームの表示切替。", "숨긴 게임 표시 여부.", "显示或隐藏这些游戏。"];
    scan_on_start, "setting": ["Procurar jogos ao abrir", "Scan for games on startup", "Buscar juegos al abrir", "起動時にゲーム検索", "실행 시 게임 검색", "启动时扫描游戏"];
    scan_on_start_desc, "context": ["Procurar a cada abertura.", "Scan every time it opens.", "Buscar en cada inicio.", "起動のたびに検索。", "실행할 때마다 검색.", "每次打开时查找。"];
    music, "setting / sound channel": ["Música", "Music", "Música", "BGM", "음악", "音乐"];
    music_desc, "context": ["Ligar ou desligar a música.", "Turn music on or off.", "Activar o desactivar la música.", "BGMのオン・オフ。", "음악 켜기 또는 끄기.", "开启或关闭音乐。"];
    music_volume, "setting": ["Volume da música", "Music volume", "Volumen de música", "BGM音量", "음악 음량", "音乐音量"];
    music_volume_desc, "context": ["Volume da música.", "Music volume.", "Volumen de la música.", "BGMの音量。", "음악 음량.", "音乐的音量。"];
    sfx, "setting / sound channel": ["Sons", "Sounds", "Sonidos", "効果音", "효과음", "音效"];
    sfx_desc, "context": ["Ligar ou desligar os efeitos.", "Turn effects on or off.", "Activar o desactivar los efectos.", "効果音のオン・オフ。", "효과음 켜기 또는 끄기.", "开启或关闭音效。"];
    sfx_volume, "setting": ["Volume dos sons", "Sound volume", "Volumen de sonidos", "効果音音量", "효과음 음량", "音效音量"];
    sfx_volume_desc, "context": ["Volume dos sons.", "Sound effects volume.", "Volumen de los sonidos.", "効果音の音量。", "효과음 음량.", "音效的音量。"];
    background_sound, "setting": ["Som em segundo plano", "Background sound", "Sonido en segundo plano", "バックグラウンド再生", "백그라운드 사운드", "后台声音"];
    background_sound_desc, "context": ["Som mesmo em segundo plano.", "Sound while in the background.", "Sonido con otra ventana delante.", "他のウィンドウ使用中も再生。", "다른 창을 볼 때도 재생.", "其他窗口在前时仍播放。"];
    scale, "setting": ["Escala da interface", "Interface scale", "Escala de la interfaz", "UIの大きさ", "UI 크기", "界面缩放"];
    scale_desc, "context": ["Tamanho de tudo na tela.", "Size of everything.", "Tamaño de todo.", "全体の大きさ。", "화면 전체 크기.", "整体大小。"];
    fullscreen, "setting / key action": ["Tela cheia", "Full screen", "Pantalla completa", "全画面", "전체 화면", "全屏"];
    fullscreen_desc, "context": ["Tela cheia ou janela.", "Full screen or window.", "Pantalla completa o ventana.", "全画面かウィンドウ。", "전체 화면 또는 창.", "全屏或窗口。"];
    fullscreen_start, "setting": ["Abrir em tela cheia", "Open in full screen", "Abrir en pantalla completa", "全画面で起動", "전체 화면으로 실행", "以全屏启动"];
    fullscreen_start_desc, "context": ["Começar em tela cheia.", "Start in full screen.", "Empezar en pantalla completa.", "起動時から全画面。", "전체 화면으로 시작.", "启动后直接全屏。"];
    animation, "setting": ["Animações", "Animations", "Animaciones", "アニメーション", "애니메이션", "动画"];
    animation_desc, "context": ["Automático segue o Windows.", "Automatic follows Windows.", "Automático sigue a Windows.", "自動はWindowsに合わせる。", "자동은 Windows 설정을 따름.", "“自动”即跟随 Windows。"];
    mode, "setting": ["Modo", "Mode", "Modo", "モード", "모드", "模式"];
    mode_desc, "context": ["Claro, escuro ou automático.", "Light, dark or automatic.", "Claro, oscuro o como Windows.", "ライト、ダーク、Windows準拠。", "라이트, 다크 또는 Windows 설정.", "浅色、深色或跟随 Windows。"];
    theme, "setting": ["Tema", "Theme", "Tema", "テーマ", "테마", "主题"];
    theme_desc, "context": ["Cores da interface.", "Interface colors.", "Colores de la interfaz.", "画面の配色。", "인터페이스 색상.", "界面配色。"];
    rotate, "setting": ["Destaque automático", "Rotate featured", "Destacado automático", "注目の自動切替", "추천 자동 전환", "自动轮播"];
    rotate_desc, "context": ["Trocar o destaque sozinho.", "Cycle the featured game.", "Cambiar solo el destacado.", "注目ゲームを自動で切替。", "추천 게임 자동 전환.", "自动切换展示的游戏。"];
    buttons, "setting": ["Desenho dos botões", "Button icons", "Iconos de botones", "ボタン表示", "버튼 아이콘", "按键图标"];
    buttons_desc, "context": ["Botões do controle mostrados.", "Controller buttons shown.", "Estilo de los botones del mando.", "表示するボタンの種類。", "표시할 컨트롤러 버튼.", "显示的手柄按键样式。"];
    confirm_with, "setting": ["Confirmar com", "Confirm with", "Confirmar con", "決定ボタン", "확인 버튼", "确认键"];
    confirm_with_desc, "context": ["O outro botão volta.", "The other button goes back.", "El otro botón vuelve.", "もう一方は「戻る」。", "다른 버튼은 뒤로.", "另一个键为返回。"];
    sensitivity, "setting": ["Sensibilidade", "Sensitivity", "Sensibilidad", "感度", "감도", "灵敏度"];
    sensitivity_desc, "context": ["Sensibilidade do analógico.", "Analog stick sensitivity.", "Sensibilidad del stick.", "スティックの感度。", "스틱 감도.", "摇杆灵敏度。"];
    repeat, "setting": ["Repetição", "Repeat speed", "Repetición", "リピート速度", "반복 속도", "重复速度"];
    repeat_desc, "context": ["Rapidez ao segurar a direção.", "Speed while holding a direction.", "Rapidez al mantener pulsado.", "方向を押し続けた時の速さ。", "방향을 누르고 있을 때 속도.", "按住方向时的速度。"];
    avatar, "settings row": ["Avatar", "Avatar", "Avatar", "アバター", "아바타", "头像"];
    first_setup, "settings row": ["Configuração inicial", "Initial setup", "Configuración inicial", "初期設定", "초기 설정", "初始设置"];
    first_setup_desc, "context": ["Nome, avatar e launchers.", "Name, avatar and launchers.", "Nombre, avatar y launchers.", "名前・アバター・ランチャー。", "이름, 아바타, 런처.", "名字、头像和启动器。"];
    version, "settings row": ["Versão", "Version", "Versión", "バージョン", "버전", "版本"];
    restore_defaults, "button": ["Restaurar padrão", "Restore defaults", "Restaurar valores", "初期値に戻す", "기본값 복원", "恢复默认"];
    reset_desc, "context": ["Favoritos, horas e nome ficam.", "Keeps favorites, hours and name.", "Conserva favoritos, horas y nombre.", "お気に入り・時間・名前は保持。", "즐겨찾기, 시간, 이름은 유지.", "保留收藏、时长和名字。"];
    change_name_desc, "context": ["Mudar o nome.", "Change your name.", "Cambiar el nombre.", "名前を変更。", "이름 변경.", "更改名字。"];
    controller_label, "settings row / table column": ["Controle", "Controller", "Mando", "コントローラー", "컨트롤러", "手柄"];
    controller_desc, "context": ["O controle usado por último.", "The last controller used.", "El último mando usado.", "最後に使ったコントローラー。", "마지막으로 사용한 컨트롤러.", "最近使用的手柄。"];
    no_controller, "value": ["Nenhum controle", "No controller", "Ningún mando", "未接続", "연결 안 됨", "未连接"];
    action_column, "key table": ["Ação", "Action", "Acción", "アクション", "동작", "功能"];
    keyboard_column, "key table": ["Teclado", "Keyboard", "Teclado", "キーボード", "키보드", "键盘"];
    move_action, "key table": ["Mover", "Move", "Mover", "移動", "이동", "移动"];
    change_section, "key table": ["Trocar seção", "Change section", "Cambiar de sección", "セクション切替", "섹션 전환", "切换栏目"];
    change_tab, "key table": ["Trocar aba", "Change tab", "Cambiar de pestaña", "タブ切替", "탭 전환", "切换标签页"];
    scale_action, "key table": ["Escala", "Scale", "Escala", "大きさ", "크기", "缩放"];

    // Valores
    automatic, "value": ["Automático", "Automatic", "Automático", "自動", "자동", "自动"];
    motion_on, "value: animations": ["Ligadas", "On", "Activadas", "オン", "켬", "开启"];
    motion_off, "value: animations": ["Desligadas", "Off", "Desactivadas", "オフ", "끔", "关闭"];
    on_m, "switch value": ["Ligado", "On", "Activado", "オン", "켬", "开启"];
    off_m, "switch value": ["Desligado", "Off", "Desactivado", "オフ", "끔", "关闭"];
    on_f, "switch value: music, full screen": ["Ligada", "On", "Activada", "オン", "켬", "开启"];
    off_f, "switch value: music, full screen": ["Desligada", "Off", "Desactivada", "オフ", "끔", "关闭"];
    on_p, "switch value: sounds": ["Ligados", "On", "Activados", "オン", "켬", "开启"];
    off_p, "switch value: sounds": ["Desligados", "Off", "Desactivados", "オフ", "끔", "关闭"];
    show, "switch value / column": ["Mostrar", "Show", "Mostrar", "表示", "표시", "显示"];
    hide_value, "switch value": ["Esconder", "Hide", "Ocultar", "非表示", "숨김", "隐藏"];
    last_used, "value: preferred launcher": ["Último usado", "Last used", "Último usado", "前回使用", "최근 사용", "上次使用"];
    mode_light, "value": ["Claro", "Light", "Claro", "ライト", "라이트", "浅色"];
    mode_dark, "value": ["Escuro", "Dark", "Oscuro", "ダーク", "다크", "深色"];
    start_login, "value: start on": ["Entrada", "Title screen", "Pantalla de título", "タイトル画面", "타이틀 화면", "标题画面"];
    minimize, "value": ["Minimizar", "Minimize", "Minimizar", "最小化", "최소화", "最小化"];
    keep_open, "value": ["Manter aberto", "Keep open", "Mantener abierto", "開いたまま", "열어 두기", "保持打开"];
    return_to_orbe, "value": ["Voltar ao Orbe", "Return to Orbe", "Volver a Orbe", "Orbeに戻る", "Orbe로 돌아가기", "返回 Orbe"];
    do_nothing, "value": ["Não fazer nada", "Do nothing", "No hacer nada", "何もしない", "아무것도 안 함", "不做任何操作"];
    hours24, "value": ["24 horas", "24-hour", "24 horas", "24時間制", "24시간제", "24 小时制"];
    hours12, "value": ["12 horas", "12-hour", "12 horas", "12時間制", "12시간제", "12 小时制"];
    slow, "value": ["Lenta", "Slow", "Lenta", "遅い", "느림", "慢"];
    medium, "value": ["Média", "Medium", "Media", "普通", "보통", "中"];
    fast, "value": ["Rápida", "Fast", "Rápida", "速い", "빠름", "快"];

    // Avatares ("Orbe" e o nome do programa)
    avatar_fish, "avatar": ["Peixe", "Fish", "Pez", "さかな", "물고기", "小鱼"];
    avatar_orbe, "avatar": ["Orbe", "Orbe", "Orbe", "Orbe", "Orbe", "Orbe"];
    avatar_planet, "avatar": ["Planeta", "Planet", "Planeta", "惑星", "행성", "行星"];
    avatar_comet, "avatar": ["Cometa", "Comet", "Cometa", "彗星", "혜성", "彗星"];
    avatar_crystal, "avatar": ["Cristal", "Crystal", "Cristal", "クリスタル", "크리스탈", "水晶"];
    avatar_jellyfish, "avatar": ["Água-viva", "Jellyfish", "Medusa", "クラゲ", "해파리", "水母"];
    avatar_dolphin, "avatar": ["Golfinho", "Dolphin", "Delfín", "イルカ", "돌고래", "海豚"];
    avatar_robot, "avatar": ["Robô", "Robot", "Robot", "ロボット", "로봇", "机器人"];
    avatar_disc, "avatar": ["Disco", "Disc", "Disco", "ディスク", "디스크", "光盘"];
    avatar_ship, "avatar": ["Nave", "Spaceship", "Nave", "宇宙船", "우주선", "飞船"];
    avatar_shell, "avatar": ["Concha", "Shell", "Concha", "貝がら", "조개", "贝壳"];

    // Temas
    tint_steel, "theme": ["Aço", "Steel", "Acero", "スチール", "스틸", "钢蓝"];
    tint_mist, "theme": ["Névoa", "Mist", "Niebla", "ミスト", "안개", "薄雾"];
    tint_abyss, "theme": ["Abismo", "Abyss", "Abismo", "深海", "심해", "深渊"];
    tint_aurora, "theme": ["Aurora", "Aurora", "Aurora", "オーロラ", "오로라", "极光"];
    tint_lagoon, "theme": ["Lagoa", "Lagoon", "Laguna", "ラグーン", "라군", "碧湖"];
    tint_amethyst, "theme": ["Ametista", "Amethyst", "Amatista", "アメジスト", "자수정", "紫晶"];
    tint_graphite, "theme": ["Grafite", "Graphite", "Grafito", "グラファイト", "그래파이트", "石墨"];
    tint_dusk, "theme": ["Crepúsculo", "Dusk", "Crepúsculo", "夕暮れ", "황혼", "暮色"];

    // Situacao do launcher
    situation, "detail row": ["Situação", "Status", "Estado", "状態", "상태", "状态"];
    installed, "value": ["Instalado", "Installed", "Instalado", "インストール済み", "설치됨", "已安装"];
    without_client, "value: games but no store app": ["Sem o programa da loja", "Store app missing", "Sin la app de la tienda", "クライアント未導入", "클라이언트 없음", "未安装客户端"];
    space_column, "column / row: disk space": ["Espaço", "Disk space", "Espacio", "容量", "용량", "占用空间"];
    warning, "detail row": ["Aviso", "Warning", "Aviso", "注意", "주의", "注意"];

    // Dias (cabecalho)
    sunday, "weekday, header": ["DOM", "SUN", "DOM", "日", "일", "周日"];
    monday, "weekday, header": ["SEG", "MON", "LUN", "月", "월", "周一"];
    tuesday, "weekday, header": ["TER", "TUE", "MAR", "火", "화", "周二"];
    wednesday, "weekday, header": ["QUA", "WED", "MIÉ", "水", "수", "周三"];
    thursday, "weekday, header": ["QUI", "THU", "JUE", "木", "목", "周四"];
    friday, "weekday, header": ["SEX", "FRI", "VIE", "金", "금", "周五"];
    saturday, "weekday, header": ["SÁB", "SAT", "SÁB", "土", "토", "周六"];

    // Avisos da leitura dos launchers
    battlenet_list, "scan warning": ["A lista de jogos do Battle.net não pôde ser lida.", "The Battle.net game list could not be read.", "No se pudo leer la lista de juegos de Battle.net.", "Battle.netのゲーム一覧を読み込めませんでした。", "Battle.net 게임 목록을 읽을 수 없습니다.", "无法读取 Battle.net 的游戏列表。"];
    steam_list, "scan warning": ["A lista de bibliotecas da Steam não pôde ser lida.", "The Steam library list could not be read.", "No se pudo leer la lista de bibliotecas de Steam.", "Steamのライブラリ一覧を読み込めませんでした。", "Steam 라이브러리 목록을 읽을 수 없습니다.", "无法读取 Steam 的游戏库列表。"];
    some_data_unread, "scan warning kept from an older version": ["Parte dos dados não pôde ser lida.", "Some data could not be read.", "No se pudieron leer algunos datos.", "一部のデータを読み込めませんでした。", "일부 데이터를 읽을 수 없습니다.", "部分数据无法读取。"];
    added_games, "group of games added by hand": ["Adicionados", "Added", "Añadidos", "追加", "직접 추가", "已添加"];
    add_game, "window title / tab": ["Adicionar jogo", "Add game", "Añadir juego", "ゲームを追加", "게임 추가", "添加游戏"];
    add_game_desc, "context": ["Adicionar um jogo pelo .exe.", "Add a game from its .exe.", "Añadir un juego con su .exe.", ".exeからゲームを追加。", ".exe 파일로 게임 추가.", "通过 .exe 添加游戏。"];
    add, "button": ["Adicionar", "Add", "Añadir", "追加", "추가", "添加"];
    edit_game, "window title": ["Editar jogo", "Edit game", "Editar juego", "ゲームを編集", "게임 편집", "编辑游戏"];
    save, "button": ["Salvar", "Save", "Guardar", "保存", "저장", "保存"];
    remove, "verb / button": ["Remover", "Remove", "Quitar", "削除", "삭제", "移除"];
    file_label, "add game: field": ["Arquivo", "File", "Archivo", "ファイル", "파일", "文件"];
    cover_label, "add game: field": ["Capa", "Cover", "Portada", "カバー", "커버", "封面"];
    args_label, "add game: field": ["Parâmetros", "Arguments", "Parámetros", "起動オプション", "실행 옵션", "启动参数"];
    choose_image, "button": ["Escolher…", "Choose…", "Elegir…", "選択…", "선택…", "选择…"];
    browse_desc, "context": ["Escolher o programa do jogo.", "Pick the game's program.", "Elegir el programa del juego.", "ゲームのプログラムを選ぶ。", "게임 실행 파일 선택.", "选择游戏程序。"];
    cover_desc, "context": ["Escolher uma imagem de capa.", "Choose a cover image.", "Elegir una imagen de portada.", "カバー画像を選ぶ。", "커버 이미지 선택.", "选择封面图片。"];
    remove_cover_desc, "context": ["Tirar a capa.", "Remove the cover.", "Quitar la portada.", "カバーを外す。", "커버 제거.", "移除封面。"];
    path_desc, "context": ["Digitar ou colar o caminho.", "Type or paste the path.", "Escribir o pegar la ruta.", "パスを入力または貼り付け。", "경로 입력 또는 붙여넣기.", "输入或粘贴路径。"];
    path_hint, "empty path field": ["Caminho do .exe", "Path to the .exe", "Ruta del .exe", ".exeのパス", ".exe 경로", ".exe 路径"];
    name_desc, "context": ["Nome que aparece no Orbe.", "Name shown in Orbe.", "Nombre que se ve en Orbe.", "Orbeに表示する名前。", "Orbe에 표시할 이름.", "在 Orbe 中显示的名称。"];
    args_desc, "context": ["Opcional: o que passar ao jogo.", "Optional: passed to the game.", "Opcional: lo que recibe el juego.", "任意：ゲームに渡す指定。", "선택: 게임에 전달할 옵션.", "可选：传给游戏的参数。"];
    optional, "empty optional field": ["Opcional", "Optional", "Opcional", "任意", "선택 사항", "可选"];
    err_empty, "add game: error": ["Indique o arquivo do jogo.", "Enter the game's file.", "Indica el archivo del juego.", "ゲームのファイルを指定してください。", "게임 파일을 지정하세요.", "请指定游戏文件。"];
    err_missing, "add game: error": ["Arquivo não encontrado.", "File not found.", "No se encontró el archivo.", "ファイルが見つかりません。", "파일을 찾을 수 없습니다.", "找不到文件。"];
    err_folder, "add game: error": ["Isso é uma pasta, não um programa.", "That is a folder, not a program.", "Eso es una carpeta, no un programa.", "これはフォルダーです。", "폴더는 추가할 수 없습니다.", "这是文件夹，不是程序。"];
    err_not_exe, "add game: error": ["Escolha um arquivo .exe.", "Choose an .exe file.", "Elige un archivo .exe.", ".exeファイルを選んでください。", ".exe 파일을 선택하세요.", "请选择 .exe 文件。"];
    err_network, "add game: error": ["Só arquivos em discos deste PC.", "Only files on this PC's drives.", "Solo archivos en discos de este PC.", "このPC内のファイルだけ追加できます。", "이 PC의 드라이브에 있는 파일만 가능합니다.", "仅支持本机磁盘上的文件。"];
    err_blocked, "add game: error": ["Esse programa não pode ser adicionado.", "That program can't be added.", "Ese programa no se puede añadir.", "このプログラムは追加できません。", "이 프로그램은 추가할 수 없습니다.", "无法添加该程序。"];
    err_itself, "add game: error": ["Esse é o próprio Orbe.", "That is Orbe itself.", "Ese es el propio Orbe.", "これはOrbe自体です。", "Orbe 자체는 추가할 수 없습니다.", "这是 Orbe 本身。"];
    err_shortcut, "add game: error": ["O atalho não aponta para um programa.", "The shortcut doesn't lead to a program.", "El acceso directo no lleva a un programa.", "ショートカットの先がプログラムではありません。", "바로 가기가 프로그램을 가리키지 않습니다.", "该快捷方式未指向程序。"];
    err_image, "add game: error": ["Não foi possível ler essa imagem.", "Could not read that image.", "No se pudo leer esa imagen.", "この画像を読み込めません。", "이미지를 읽을 수 없습니다.", "无法读取该图片。"];
    game_added, "toast": ["Jogo adicionado", "Game added", "Juego añadido", "ゲームを追加しました", "게임을 추가했습니다", "已添加游戏"];
    remove_desc, "context": ["Tirar do Orbe (o arquivo fica).", "Remove from Orbe (keeps the file).", "Quitar de Orbe (el archivo se queda).", "Orbeから削除（ファイルは残ります）。", "Orbe에서 삭제 (파일은 유지).", "从 Orbe 移除（保留文件）。"];
    edit_desc, "context": ["Alterar arquivo, nome ou capa.", "Change file, name or cover.", "Cambiar archivo, nombre o portada.", "ファイル・名前・カバーを変更。", "파일, 이름, 커버 변경.", "修改文件、名称或封面。"];
    rename, "verb / window title": ["Renomear", "Rename", "Renombrar", "名前を変更", "이름 바꾸기", "重命名"];
    rename_desc, "context": ["Mudar o nome mostrado.", "Change the shown name.", "Cambiar el nombre mostrado.", "表示名を変更。", "표시 이름 변경.", "修改显示名称。"];
    original_name, "button": ["Usar nome original", "Use original name", "Usar nombre original", "元の名前に戻す", "원래 이름 사용", "使用原名称"];
    original_name_desc, "context": ["Voltar ao nome de antes.", "Back to the original name.", "Volver al nombre original.", "元の名前に戻す。", "원래 이름으로 복원.", "恢复原来的名称。"];
    missing_exe, "question balloon": ["O arquivo do jogo não está mais lá.", "The game's file is no longer there.", "El archivo del juego ya no está.", "ゲームのファイルが見つかりません。", "게임 파일이 없어졌습니다.", "游戏文件已不存在。"];
    open_failed_added, "message": ["Não foi possível abrir o jogo.", "Could not open the game.", "No se pudo abrir el juego.", "ゲームを起動できませんでした。", "게임을 실행할 수 없습니다.", "无法启动游戏。"];
    play_added_desc, "context": ["Jogar.", "Play.", "Jugar.", "プレイする。", "플레이.", "开始游戏。"];
    clear_all, "button": ["Limpar tudo", "Clear all", "Limpiar todo", "すべて消去", "모두 지우기", "全部清除"];
    clear_all_desc, "context": ["Dispensar todos os avisos.", "Dismiss every notice.", "Descartar todos los avisos.", "すべてのお知らせを消去。", "모든 알림 지우기.", "清除所有通知。"];
    dismiss, "verb": ["Dispensar", "Dismiss", "Descartar", "消去", "지우기", "清除"];
    dismiss_desc, "context": ["Dispensar este aviso.", "Dismiss this notice.", "Descartar este aviso.", "このお知らせを消去。", "이 알림 지우기.", "清除此通知。"];
    title_bar, "setting": ["Barra de título", "Title bar", "Barra de título", "タイトルバー", "제목 표시줄", "标题栏"];
    title_bar_desc, "context": ["Barra do Orbe ou do Windows.", "Orbe's bar or the Windows one.", "La barra de Orbe o la de Windows.", "OrbeかWindowsのバー。", "Orbe 또는 Windows 제목 표시줄.", "使用 Orbe 或 Windows 的标题栏。"];
    image_files, "file window filter": ["Imagens", "Images", "Imágenes", "画像", "이미지", "图片"];
    program_files, "file window filter": ["Programas e atalhos", "Programs and shortcuts", "Programas y accesos directos", "プログラムとショートカット", "프로그램 및 바로 가기", "程序和快捷方式"];

    // Atualizacao
    update_title, "window title": ["Atualização", "Update", "Actualización", "アップデート", "업데이트", "更新"];
    update_now, "button: download, install and restart": ["Atualizar", "Update", "Actualizar", "更新する", "업데이트", "更新"];
    later, "button": ["Depois", "Later", "Después", "後で", "나중에", "以后"];
    update_restarts, "update dialog and progress": ["O Orbe reinicia ao terminar.", "Orbe will restart when done.", "Orbe se reiniciará al terminar.", "完了後にOrbeが再起動します。", "완료되면 Orbe가 다시 시작됩니다.", "完成后 Orbe 将重启。"];
    restarting, "progress": ["Reiniciando o Orbe…", "Restarting Orbe…", "Reiniciando Orbe…", "Orbeを再起動中…", "Orbe를 다시 시작하는 중…", "正在重启 Orbe…"];
    see_update_desc, "context: update notice": ["Ver a atualização.", "View the update.", "Ver la actualización.", "アップデートを見る。", "업데이트 보기.", "查看更新。"];
    check_updates, "setting": ["Ver atualizações ao abrir", "Check updates on startup", "Actualizaciones al abrir", "起動時に更新を確認", "실행 시 업데이트 확인", "启动时检查更新"];
    check_updates_desc, "context": ["Consultar o GitHub ao abrir.", "Asks GitHub when Orbe opens.", "Consulta GitHub al abrir.", "起動時にGitHubで確認。", "실행할 때 GitHub에서 확인.", "打开时向 GitHub 查询。"];
    check_update, "button": ["Procurar atualização", "Check for update", "Buscar actualización", "更新を確認", "업데이트 확인", "检查更新"];
    checking_update, "button while checking": ["Procurando…", "Checking…", "Buscando…", "確認中…", "확인 중…", "检查中…"];
    check_update_desc, "context": ["Ver se há versão nova.", "Look for a new version.", "Ver si hay una versión nueva.", "新しいバージョンを確認。", "새 버전이 있는지 확인.", "查看是否有新版本。"];
    up_to_date, "message": ["O Orbe já está atualizado.", "Orbe is up to date.", "Orbe está al día.", "Orbeは最新です。", "Orbe는 최신 버전입니다.", "Orbe 已是最新版本。"];
    no_connection, "message": ["Sem conexão.", "No connection.", "Sin conexión.", "接続できません。", "연결할 수 없습니다.", "无法连接网络。"];
    check_failed, "message": ["Não foi possível verificar agora.", "Could not check right now.", "No se pudo comprobar ahora.", "今は確認できません。", "지금은 확인할 수 없습니다.", "暂时无法检查。"];
    demo_no_updates, "message": ["A demonstração não usa a rede.", "The demo does not use the network.", "La demostración no usa la red.", "デモはネットワークを使いません。", "데모는 네트워크를 사용하지 않습니다.", "演示模式不使用网络。"];
    update_game_running, "message": ["Termine o jogo antes.", "Finish your game first.", "Termina el juego primero.", "先にゲームを終了してください。", "먼저 게임을 종료하세요.", "请先结束游戏。"];
    update_read_only, "question balloon": ["O Orbe não pode gravar nesta pasta. Baixe a versão nova pela página.", "Orbe cannot write to this folder. Get the new version from the page.", "Orbe no puede escribir en esta carpeta. Descarga la versión nueva desde la página.", "このフォルダーには書き込めません。ページから新しいバージョンを入手してください。", "이 폴더에 쓸 수 없습니다. 페이지에서 새 버전을 받으세요.", "无法写入此文件夹。请从网页下载新版本。"];
    open_page, "button": ["Abrir página", "Open page", "Abrir página", "ページを開く", "페이지 열기", "打开网页"];
    download_failed, "message": ["Não foi possível baixar. Nada mudou.", "Download failed. Nothing changed.", "No se pudo descargar. No cambió nada.", "ダウンロードできません。何も変更していません。", "다운로드하지 못했습니다. 변경된 것은 없습니다.", "下载失败，未做任何更改。"];
    verify_failed, "message": ["O download não passou na verificação. Nada mudou.", "The download failed verification. Nothing changed.", "La descarga no pasó la verificación. No cambió nada.", "ダウンロードの検証に失敗しました。何も変更していません。", "다운로드 검증에 실패했습니다. 변경된 것은 없습니다.", "下载内容校验失败，未做任何更改。"];
}

templates! {
    update_available(version), "notice": ["Orbe {version} disponível", "Orbe {version} is available", "Orbe {version} disponible", "Orbe {version} が利用できます", "Orbe {version} 사용 가능", "Orbe {version} 可用"];
    installed_version(version), "update dialog": ["Versão instalada: {version}", "Installed version: {version}", "Versión instalada: {version}", "現在のバージョン: {version}", "설치된 버전: {version}", "当前版本：{version}"];
    new_version(version), "update dialog": ["Versão nova: {version}", "New version: {version}", "Versión nueva: {version}", "新しいバージョン: {version}", "새 버전: {version}", "新版本：{version}"];
    downloading(version, percent), "progress": ["Baixando {version}: {percent}%", "Downloading {version}: {percent}%", "Descargando {version}: {percent}%", "{version} をダウンロード中: {percent}%", "{version} 다운로드 중: {percent}%", "正在下载 {version}：{percent}%"];
    update_failed(version), "message": ["A atualização falhou; o Orbe continua na versão {version}.", "The update failed; Orbe stays on version {version}.", "La actualización falló; Orbe sigue en la versión {version}.", "更新に失敗しました。バージョン{version}のままです。", "업데이트에 실패했습니다. Orbe는 {version} 버전 그대로입니다.", "更新失败，Orbe 仍为 {version} 版本。"];
    // Frases com parametros. `launcher` leva o artigo so em portugues.
    order_is(value), "context: sort button": ["Ordem: {value}.", "Order: {value}.", "Orden: {value}.", "並び順: {value}。", "정렬: {value}.", "排序：{value}。"];
    search_title(query), "library title while searching": ["Busca: {query}", "Search: {query}", "Búsqueda: {query}", "検索: {query}", "검색: {query}", "搜索：{query}"];
    see(name), "context: launcher tab": ["Ver {name}.", "View {name}.", "Ver {name}.", "{name}を見る。", "{name} 보기.", "查看 {name}。"];
    see_details(name), "context: game": ["Ver detalhes de {name}.", "View details for {name}.", "Ver detalles de {name}.", "{name}の詳細を見る。", "{name} 상세 정보 보기.", "查看 {name} 的详情。"];
    feature(name), "context: feature a game": ["Destacar {name}.", "Feature {name}.", "Destacar {name}.", "{name}を注目表示。", "{name} 추천 표시.", "展示 {name}。"];
    play_by(launcher), "context: play button": ["Jogar {launcher}.", "Play via {launcher}.", "Jugar en {launcher}.", "{launcher}でプレイ。", "{launcher}에서 플레이.", "通过 {launcher} 开始游戏。"];
    opening_by(launcher), "launch band": ["Abrindo {launcher}…", "Opening via {launcher}…", "Abriendo en {launcher}…", "{launcher}で起動中…", "{launcher}에서 실행 중…", "正在通过 {launcher} 启动…"];
    loading_game(name), "launch band": ["Carregando {name}…", "Loading {name}…", "Cargando {name}…", "{name}を読み込み中…", "{name} 불러오는 중…", "正在载入 {name}…"];
    reading_library(launcher), "rescan band": ["Lendo a biblioteca {launcher}…", "Reading your {launcher} library…", "Leyendo la biblioteca de {launcher}…", "{launcher}のライブラリを確認中…", "{launcher} 라이브러리 확인 중…", "正在读取 {launcher} 游戏库…"];
    open_failed(launcher), "error dialog": ["Não foi possível abrir {launcher}.", "Could not open via {launcher}.", "No se pudo abrir en {launcher}.", "{launcher}で起動できませんでした。", "{launcher}에서 실행하지 못했습니다.", "无法通过 {launcher} 启动。"];
    not_detected(name), "error dialog": ["Não encontrei {name} aberto.", "Could not find {name} running.", "No se detectó {name} en ejecución.", "{name}の起動を確認できませんでした。", "{name} 실행을 확인하지 못했습니다.", "未检测到 {name} 正在运行。"];
    games_of(launcher), "context: launcher games": ["Jogos {launcher}.", "{launcher} games.", "Juegos de {launcher}.", "{launcher}のゲーム。", "{launcher} 게임.", "{launcher} 的游戏。"];
    show_in_orbe(name), "context: launcher switch": ["Mostrar {name} no Orbe.", "Show {name} in Orbe.", "Mostrar {name} en Orbe.", "Orbeに{name}を表示。", "Orbe에 {name} 표시.", "在 Orbe 中显示 {name}。"];
    launcher_missing(name), "launcher not found": ["{name}", "{name} not found", "No se encontró {name}", "{name}が見つかりません", "{name} 찾을 수 없음", "未找到 {name}"];
    use_avatar(name), "context": ["Usar o avatar {name}.", "Use the {name} avatar.", "Usar el avatar {name}.", "アバター「{name}」を使う。", "{name} 아바타 사용.", "使用“{name}”头像。"];
    use_theme(name), "context": ["Usar o tema {name}.", "Use the {name} theme.", "Usar el tema {name}.", "テーマ「{name}」を使う。", "{name} 테마 사용.", "使用“{name}”主题。"];
    use_language(name), "context": ["Usar {name}.", "Use {name}.", "Usar {name}.", "{name}を使う。", "{name} 사용.", "使用{name}。"];
    last_session(date, time), "home, under the featured game": ["Última sessão {date} {time}", "Last played {date} {time}", "Última sesión {date} {time}", "前回プレイ {date} {time}", "최근 플레이 {date} {time}", "上次游玩 {date} {time}"];
    header_date(date, weekday, time), "top bar clock": ["{weekday} {date} {time}", "{weekday} {date} {time}", "{weekday} {date} {time}", "{date}({weekday}) {time}", "{date} ({weekday}) {time}", "{date} {weekday} {time}"];
    time_am(clock), "12-hour clock, morning": ["{clock} AM", "{clock} AM", "{clock} a. m.", "午前{clock}", "오전 {clock}", "上午{clock}"];
    time_pm(clock), "12-hour clock, afternoon": ["{clock} PM", "{clock} PM", "{clock} p. m.", "午後{clock}", "오후 {clock}", "下午{clock}"];
    hours_value(value), "play time": ["{value} h", "{value} h", "{value} h", "{value}時間", "{value}시간", "{value}小时"];
    one_game_found(n), "notice / toast, singular": ["{n} jogo encontrado", "{n} game found", "{n} juego encontrado", "{n}本のゲームを検出", "게임 {n}개 발견", "找到 {n} 款游戏"];
    many_games_found(n), "notice / toast, plural": ["{n} jogos encontrados", "{n} games found", "{n} juegos encontrados", "{n}本のゲームを検出", "게임 {n}개 발견", "找到 {n} 款游戏"];
    scan_count(read, total), "setup scan progress": ["{read} de {total}", "{read} of {total}", "{read} de {total}", "{read} / {total}", "{read} / {total}", "{read} / {total}"];
    volume_is(channel, volume), "context: sound button": ["{channel}: volume {volume}.", "{channel}: volume {volume}.", "{channel}: volumen {volume}.", "{channel}: 音量 {volume}。", "{channel}: 음량 {volume}.", "{channel}：音量 {volume}。"];
    muted(channel), "context: sound button": ["{channel}: sem som.", "{channel}: muted.", "{channel}: sin sonido.", "{channel}: ミュート。", "{channel}: 음소거.", "{channel}：已静音。"];
    scale_toast(percent), "toast": ["Escala da interface: {percent}%", "Interface scale: {percent}%", "Escala de la interfaz: {percent}%", "UIの大きさ: {percent}%", "UI 크기: {percent}%", "界面缩放：{percent}%"];
    not_saved(reason), "toast": ["Os ajustes não serão salvos: {reason}", "Settings will not be saved: {reason}", "Los ajustes no se guardarán: {reason}", "設定は保存されません: {reason}", "설정이 저장되지 않습니다: {reason}", "设置将不会保存：{reason}"];
    pad_named(brand), "controller name": ["Controle {brand}", "{brand} controller", "Mando {brand}", "{brand}コントローラー", "{brand} 컨트롤러", "{brand} 手柄"];
    one_client_missing(n, launcher), "scan warning, singular": ["{n} jogo encontrado, mas {launcher} não está instalado.", "{n} game found, but {launcher} is not installed.", "{n} juego encontrado, pero falta instalar {launcher}.", "{n}本のゲームがありますが、{launcher}が未インストールです。", "게임 {n}개를 찾았지만 {launcher} 클라이언트가 없습니다.", "找到 {n} 款游戏，但未安装 {launcher}。"];
    many_client_missing(n, launcher), "scan warning, plural": ["{n} jogos encontrados, mas {launcher} não está instalado.", "{n} games found, but {launcher} is not installed.", "{n} juegos encontrados, pero falta instalar {launcher}.", "{n}本のゲームがありますが、{launcher}が未インストールです。", "게임 {n}개를 찾았지만 {launcher} 클라이언트가 없습니다.", "找到 {n} 款游戏，但未安装 {launcher}。"];
    one_data_unread(n, launcher), "scan warning, singular": ["{n} jogo {launcher} tem dados que não puderam ser lidos.", "{n} {launcher} game has data that could not be read.", "{n} juego de {launcher} tiene datos ilegibles.", "{launcher}のゲーム{n}本のデータを読み込めません。", "{launcher} 게임 {n}개의 데이터를 읽을 수 없습니다.", "{launcher} 有 {n} 款游戏的数据无法读取。"];
    many_data_unread(n, launcher), "scan warning, plural": ["{n} jogos {launcher} têm dados que não puderam ser lidos.", "{n} {launcher} games have data that could not be read.", "{n} juegos de {launcher} tienen datos ilegibles.", "{launcher}のゲーム{n}本のデータを読み込めません。", "{launcher} 게임 {n}개의 데이터를 읽을 수 없습니다.", "{launcher} 有 {n} 款游戏的数据无法读取。"];
    epic_unread(error), "scan warning": ["Não foi possível ler os manifestos da Epic: {error}", "Could not read the Epic manifests: {error}", "No se pudieron leer los manifiestos de Epic: {error}", "Epicのマニフェストを読み込めません: {error}", "Epic 매니페스트를 읽을 수 없음: {error}", "无法读取 Epic 清单：{error}"];
    one_manifest(n, store), "scan warning, singular": ["{n} manifesto {store} não pôde ser lido.", "{n} {store} manifest could not be read.", "No se pudo leer {n} manifiesto de {store}.", "{store}のマニフェスト{n}件を読み込めません。", "{store} 매니페스트 {n}개를 읽을 수 없습니다.", "无法读取 {n} 个 {store} 清单。"];
    many_manifests(n, store), "scan warning, plural": ["{n} manifestos {store} não puderam ser lidos.", "{n} {store} manifests could not be read.", "No se pudieron leer {n} manifiestos de {store}.", "{store}のマニフェスト{n}件を読み込めません。", "{store} 매니페스트 {n}개를 읽을 수 없습니다.", "无法读取 {n} 个 {store} 清单。"];
    one_game_file(n), "scan warning, singular": ["{n} arquivo de jogo da GOG não pôde ser lido.", "{n} GOG game file could not be read.", "No se pudo leer {n} archivo de juego de GOG.", "GOGのゲームファイル{n}件を読み込めません。", "GOG 게임 파일 {n}개를 읽을 수 없습니다.", "无法读取 {n} 个 GOG 游戏文件。"];
    many_game_files(n), "scan warning, plural": ["{n} arquivos de jogo da GOG não puderam ser lidos.", "{n} GOG game files could not be read.", "No se pudieron leer {n} archivos de juego de GOG.", "GOGのゲームファイル{n}件を読み込めません。", "GOG 게임 파일 {n}개를 읽을 수 없습니다.", "无法读取 {n} 个 GOG 游戏文件。"];
    scan_failed(launcher), "scan warning": ["A leitura {launcher} falhou inesperadamente.", "Reading {launcher} failed unexpectedly.", "La lectura de {launcher} falló inesperadamente.", "{launcher}の読み込みに失敗しました。", "{launcher} 읽기에 실패했습니다.", "读取 {launcher} 时意外失败。"];
    steam_library(path), "scan warning": ["Biblioteca da Steam inacessível: {path}", "Steam library unreachable: {path}", "Biblioteca de Steam inaccesible: {path}", "Steamライブラリにアクセスできません: {path}", "Steam 라이브러리에 접근할 수 없음: {path}", "无法访问 Steam 库：{path}"];
    xbox_packages(error), "scan warning": ["Não foi possível consultar os pacotes do Windows: {error}", "Could not query Windows packages: {error}", "No se pudieron consultar los paquetes de Windows: {error}", "Windowsのパッケージを確認できません: {error}", "Windows 패키지를 확인할 수 없음: {error}", "无法查询 Windows 应用包：{error}"];
    err_duplicate(name), "add game: error": ["Esse jogo já está no Orbe: {name}.", "Already in Orbe: {name}.", "Ya está en Orbe: {name}.", "登録済みです：{name}", "이미 추가된 게임입니다: {name}", "该游戏已添加：{name}"];
    remove_question(name), "question balloon": ["Remover {name} do Orbe? O arquivo não é apagado.", "Remove {name} from Orbe? The file is not deleted.", "¿Quitar {name} de Orbe? El archivo no se borra.", "{name}をOrbeから削除しますか？ファイルは残ります。", "Orbe에서 {name}을(를) 삭제할까요? 파일은 지워지지 않습니다.", "要从 Orbe 移除 {name} 吗？文件不会删除。"];
}

#[cfg(test)]
pub fn entries() -> impl Iterator<Item = &'static Entry> {
    TEXTS.iter().chain(TEMPLATES)
}

pub fn games_found(n: usize) -> String {
    if n == 1 {
        one_game_found(n)
    } else {
        many_games_found(n)
    }
}
