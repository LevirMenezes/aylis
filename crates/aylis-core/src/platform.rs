//! Serviços de plataforma: os traits que cada sistema implementa.
//!
//! O core só conhece estes traits. Cada plataforma (Windows, Linux, web, Android, iOS)
//! fornece as implementações num crate próprio e as entrega ao [`Ui`](crate::Ui) em
//! [`Services`]. Sem serviços (por exemplo em testes), o `Ui` funciona normalmente,
//! só não abre janelas.

use crate::canvas::TextService;
use crate::geometry::{RectF, SizeF};

/// Identificador de uma janela nativa.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(pub u64);

/// Identificador de um timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TimerId(pub u64);

/// Janelas nativas (como `IFMXWindowService`).
pub trait WindowService {
    fn create_window(&mut self, title: &str, size: SizeF) -> WindowId;
    fn close_window(&mut self, window: WindowId);
    fn set_title(&mut self, window: WindowId, title: &str);
    fn set_size(&mut self, window: WindowId, size: SizeF);
    /// Pede que a janela seja repintada no próximo frame.
    fn request_redraw(&mut self, window: WindowId);
    /// Escala de DPI da janela (1.0 = 96 dpi).
    fn scale_factor(&self, window: WindowId) -> f32;
}

/// Timers e frames (como `IFMXTimerService`).
pub trait TimerService {
    fn start_timer(&mut self, interval_ms: u32, repeat: bool) -> TimerId;
    fn stop_timer(&mut self, timer: TimerId);
    /// Pede um frame (usado pelas animações; só enquanto houver animação ativa).
    fn request_frame(&mut self);
    /// Relógio monotônico em segundos.
    fn now(&self) -> f64;
}

/// O armazenamento local do app: pares de chave e texto que ficam de uma execução para a
/// outra (o `localStorage` do navegador; um arquivo na pasta de dados do app nas outras
/// plataformas). Os apps usam o componente `LocalStorage` ou o [`crate::storage`], que
/// guarda na memória quando a plataforma não tem o serviço.
pub trait StorageService {
    fn get(&self, key: &str) -> Option<String>;
    /// Grava já (o app pode fechar logo depois); o erro é o do disco ou da cota do navegador.
    fn set(&mut self, key: &str, value: &str) -> Result<(), String>;
    fn remove(&mut self, key: &str) -> Result<(), String>;
    /// As chaves guardadas, em ordem alfabética.
    fn keys(&self) -> Vec<String>;
}

/// Área de transferência (como `IFMXClipboardService`). Os controles e os apps usam o
/// [`crate::clipboard`], que guarda no processo o que a plataforma não souber guardar.
pub trait ClipboardService {
    fn get_text(&mut self) -> Option<String>;
    fn set_text(&mut self, text: &str);

    /// Grava tudo de uma vez (o que estava sai), cada formato que a plataforma souber.
    fn set_content(&mut self, content: &crate::clipboard::ClipboardContent) {
        self.set_text(content.text.as_deref().unwrap_or(""));
    }

    fn get_html(&mut self) -> Option<String> {
        None
    }

    fn get_image(&mut self) -> Option<crate::Image> {
        None
    }

    /// Os bytes de um formato do app gravado pela plataforma (o de outra instância também).
    fn get_data(&mut self, _format: &str) -> Option<Vec<u8>> {
        None
    }

    /// Se a plataforma tem o formato (`clipboard::HTML`, `IMAGE` ou um do app) agora.
    fn has(&mut self, format: &str) -> bool {
        match format {
            crate::clipboard::HTML => self.get_html().is_some(),
            crate::clipboard::IMAGE => self.get_image().is_some(),
            _ => self.get_data(format).is_some(),
        }
    }

    /// O número que muda a cada cópia (de qualquer app), onde a plataforma conta; sem ele,
    /// a cópia do processo vale enquanto o texto da plataforma for o mesmo.
    fn sequence(&mut self) -> Option<u64> {
        None
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorShape {
    #[default]
    Default,
    Pointer,
    Text,
    Wait,
    Crosshair,
    Move,
    NotAllowed,
    ResizeHorizontal,
    ResizeVertical,
    ResizeNeSw,
    ResizeNwSe,
    /// A mão aberta (o que se pode agarrar e arrastar) e a fechada (arrastando).
    Grab,
    Grabbing,
    /// Sem cursor (o vídeo tocando com o mouse parado).
    None,
}

impl CursorShape {
    pub const ALL: [CursorShape; 14] = [
        CursorShape::Default,
        CursorShape::Pointer,
        CursorShape::Text,
        CursorShape::Wait,
        CursorShape::Crosshair,
        CursorShape::Move,
        CursorShape::NotAllowed,
        CursorShape::ResizeHorizontal,
        CursorShape::ResizeVertical,
        CursorShape::ResizeNeSw,
        CursorShape::ResizeNwSe,
        CursorShape::Grab,
        CursorShape::Grabbing,
        CursorShape::None,
    ];
}

impl crate::prop::PropEnum for CursorShape {
    const NAMES: &'static [&'static str] = &[
        "default",
        "pointer",
        "text",
        "wait",
        "crosshair",
        "move",
        "not_allowed",
        "resize_horizontal",
        "resize_vertical",
        "resize_ne_sw",
        "resize_nw_se",
        "grab",
        "grabbing",
        "none",
    ];

    fn from_index(index: usize) -> Option<Self> {
        CursorShape::ALL.get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Cursor do mouse (como `IFMXCursorService`). Plataformas sem mouse podem ignorar.
pub trait CursorService {
    fn set_cursor(&mut self, shape: CursorShape);
}

/// Aparência preferida pelo sistema.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    Light,
    Dark,
}

/// Tela (como `IFMXScreenService`).
pub trait ScreenService {
    fn screen_size(&self) -> SizeF;
    fn scale_factor(&self) -> f32;
    /// Tema claro/escuro do sistema operacional.
    fn appearance(&self) -> Appearance;
}

/// Tipo de teclado virtual a mostrar no mobile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyboardKind {
    #[default]
    Text,
    Number,
    Decimal,
    Phone,
    Email,
    Url,
}

/// Teclado virtual e IME (como `IFMXVirtualKeyboardService`).
pub trait TextInputService {
    fn show_keyboard(&mut self, kind: KeyboardKind);
    fn hide_keyboard(&mut self);
    /// Onde está o cursor de texto (para a janela de composição do IME).
    fn set_ime_rect(&mut self, rect: RectF);
}

/// Formatos regionais (os do CLDR, o banco de dados de idiomas do Unicode).
#[derive(Clone, Debug, PartialEq)]
pub struct LocaleInfo {
    pub decimal_separator: char,
    pub thousand_separator: char,
    /// Os tamanhos dos grupos de dígitos: o primeiro (o da direita) e os seguintes. Quase todos
    /// usam `[3, 3]` (`1.234.567`); o hindi e o bengali, `[3, 2]` (`12,34,567`).
    pub grouping: [u8; 2],
    pub short_date_format: String,
    pub long_time_format: String,
    pub currency_symbol: String,
    /// A moeda depois do número (`1.234,56 €`), e não antes (`R$ 1.234,56`).
    pub currency_after: bool,
    /// Nomes dos meses (janeiro a dezembro) e dos dias da semana abreviados (domingo
    /// primeiro), para calendários.
    pub month_names: [&'static str; 12],
    /// Os meses abreviados (`jan`, `févr.`, `1月`): cortar o nome inteiro não serve em todo
    /// idioma.
    pub short_month_names: [&'static str; 12],
    pub short_day_names: [&'static str; 7],
    /// Primeiro dia da semana nos calendários (0 = domingo, 1 = segunda, 6 = sábado).
    pub first_day_of_week: u8,
}

const MONTHS_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const SHORT_MONTHS_EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAYS_EN: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

impl Default for LocaleInfo {
    fn default() -> Self {
        Self {
            decimal_separator: '.',
            thousand_separator: ',',
            grouping: [3, 3],
            short_date_format: "yyyy-mm-dd".into(),
            long_time_format: "hh:nn:ss".into(),
            currency_symbol: "$".into(),
            currency_after: false,
            month_names: MONTHS_EN,
            short_month_names: SHORT_MONTHS_EN,
            short_day_names: DAYS_EN,
            first_day_of_week: 0,
        }
    }
}

/// Os nomes de um idioma: os meses, os meses abreviados e os dias abreviados (domingo
/// primeiro).
struct Names {
    months: [&'static str; 12],
    short_months: [&'static str; 12],
    days: [&'static str; 7],
}

const PT: Names = Names {
    months: ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"],
    short_months: ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"],
    days: ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"],
};
const ES: Names = Names {
    months: ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
    short_months: ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"],
    days: ["dom", "lun", "mar", "mié", "jue", "vie", "sáb"],
};
const EN: Names = Names { months: MONTHS_EN, short_months: SHORT_MONTHS_EN, days: DAYS_EN };
const FR: Names = Names {
    months: ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
    short_months: ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."],
    days: ["dim.", "lun.", "mar.", "mer.", "jeu.", "ven.", "sam."],
};
const DE: Names = Names {
    months: ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
    short_months: ["Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sept.", "Okt.", "Nov.", "Dez."],
    days: ["So.", "Mo.", "Di.", "Mi.", "Do.", "Fr.", "Sa."],
};
// O russo: o nome sozinho (o do título do calendário), não o de "5 января".
const RU: Names = Names {
    months: ["январь", "февраль", "март", "апрель", "май", "июнь", "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"],
    short_months: ["янв.", "февр.", "март", "апр.", "май", "июнь", "июль", "авг.", "сент.", "окт.", "нояб.", "дек."],
    days: ["вс", "пн", "вт", "ср", "чт", "пт", "сб"],
};
const ZH: Names = Names {
    months: ["一月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "十一月", "十二月"],
    short_months: ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
    days: ["周日", "周一", "周二", "周三", "周四", "周五", "周六"],
};
const JA: Names = Names {
    months: ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
    short_months: ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
    days: ["日", "月", "火", "水", "木", "金", "土"],
};
const HI: Names = Names {
    months: ["जनवरी", "फ़रवरी", "मार्च", "अप्रैल", "मई", "जून", "जुलाई", "अगस्त", "सितंबर", "अक्तूबर", "नवंबर", "दिसंबर"],
    short_months: ["जन॰", "फ़र॰", "मार्च", "अप्रैल", "मई", "जून", "जुल॰", "अग॰", "सित॰", "अक्तू॰", "नव॰", "दिस॰"],
    days: ["रवि", "सोम", "मंगल", "बुध", "गुरु", "शुक्र", "शनि"],
};
const AR: Names = Names {
    months: ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"],
    short_months: ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"],
    days: ["الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت"],
};
const BN: Names = Names {
    months: ["জানুয়ারী", "ফেব্রুয়ারী", "মার্চ", "এপ্রিল", "মে", "জুন", "জুলাই", "আগস্ট", "সেপ্টেম্বর", "অক্টোবর", "নভেম্বর", "ডিসেম্বর"],
    short_months: ["জানু", "ফেব", "মার্চ", "এপ্রি", "মে", "জুন", "জুল", "আগ", "সেপ", "অক্টো", "নভে", "ডিসে"],
    days: ["রবি", "সোম", "মঙ্গল", "বুধ", "বৃহস্পতি", "শুক্র", "শনি"],
};
const ID: Names = Names {
    months: ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"],
    short_months: ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"],
    days: ["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"],
};

/// Monta um `LocaleInfo`: separadores (decimal, milhar), data, moeda, onde a moeda vai, os
/// nomes e o primeiro dia da semana.
fn locale(decimal: char, thousands: char, date: &str, currency: &str, currency_after: bool, names: Names, first_day: u8) -> LocaleInfo {
    LocaleInfo {
        decimal_separator: decimal,
        thousand_separator: thousands,
        grouping: [3, 3],
        short_date_format: date.into(),
        long_time_format: "hh:nn:ss".into(),
        currency_symbol: currency.into(),
        currency_after,
        month_names: names.months,
        short_month_names: names.short_months,
        short_day_names: names.days,
        first_day_of_week: first_day,
    }
}

/// O espaço fino que o francês usa entre os milhares (`1 234,56`).
const NARROW_SPACE: char = '\u{202F}';
const NO_BREAK_SPACE: char = '\u{00A0}';

impl LocaleInfo {
    /// Português do Brasil: `1.234,56`, `dd/mm/yyyy`, `R$`.
    pub fn pt_br() -> Self {
        locale(',', '.', "dd/mm/yyyy", "R$", false, PT, 0)
    }

    /// Espanhol (da Espanha): `1.234,56`, `dd/mm/yyyy`, `€` depois, semana começando na segunda.
    pub fn es() -> Self {
        locale(',', '.', "dd/mm/yyyy", "€", true, ES, 1)
    }

    /// Inglês dos EUA: `1,234.56`, `mm/dd/yyyy`, `$`.
    pub fn en_us() -> Self {
        Self { short_date_format: "mm/dd/yyyy".into(), ..Self::default() }
    }

    /// Os formatos de um idioma (`pt-BR`, `de`, `fr-CA`, `zh-TW`...). A região muda a moeda e
    /// às vezes a data e os separadores; sem região, vale a principal do idioma (o Brasil para
    /// `pt`, os EUA para `en`, a Espanha para `es`). Idioma desconhecido: o inglês dos EUA.
    pub fn for_language(tag: &str) -> Self {
        let lower = tag.to_ascii_lowercase().replace('_', "-");
        let mut parts = lower.split('-');
        let language = parts.next().unwrap_or_default();
        // A região: a parte de duas letras (ou três dígitos, `es-419`), pulando a escrita
        // (`zh-Hant-TW`).
        let region = parts.find(|p| p.len() == 2 || (p.len() == 3 && p.chars().all(|c| c.is_ascii_digit()))).unwrap_or("");
        match (language, region) {
            // Sem idioma no projeto: o português do Brasil, como sempre foi.
            ("", _) => Self::pt_br(),
            ("pt", "pt" | "ao" | "mz") => locale(',', NO_BREAK_SPACE, "dd/mm/yyyy", if region == "pt" { "€" } else if region == "ao" { "Kz" } else { "MTn" }, true, PT, 1),
            ("pt", _) => Self::pt_br(),
            ("en", "gb" | "ie") => locale('.', ',', "dd/mm/yyyy", if region == "gb" { "£" } else { "€" }, false, EN, 1),
            ("en", "au" | "nz") => locale('.', ',', "dd/mm/yyyy", "$", false, EN, 1),
            ("en", "ca") => locale('.', ',', "yyyy-mm-dd", "$", false, EN, 0),
            ("en", "in") => Self { grouping: [3, 2], ..locale('.', ',', "dd/mm/yyyy", "₹", false, EN, 0) },
            ("en", _) => Self::en_us(),
            // A América Latina: semana no domingo; o México e os EUA com ponto decimal.
            ("es", "mx" | "us" | "419") => locale('.', ',', "dd/mm/yyyy", "$", false, ES, 0),
            ("es", "ar" | "co" | "cl" | "uy" | "py" | "ve" | "ec" | "bo") => locale(',', '.', "dd/mm/yyyy", "$", false, ES, if region == "ar" || region == "co" { 0 } else { 1 }),
            ("es", "pe") => locale('.', ',', "dd/mm/yyyy", "S/", false, ES, 0),
            ("es", _) => Self::es(),
            ("fr", "ca") => locale(',', NO_BREAK_SPACE, "yyyy-mm-dd", "$", true, FR, 0),
            ("fr", "ch") => locale(',', NARROW_SPACE, "dd.mm.yyyy", "CHF", true, FR, 1),
            ("fr", _) => locale(',', NARROW_SPACE, "dd/mm/yyyy", "€", true, FR, 1),
            ("de", "ch" | "li") => locale('.', '\u{2019}', "dd.mm.yyyy", "CHF", false, DE, 1),
            ("de", _) => locale(',', '.', "dd.mm.yyyy", "€", true, DE, 1),
            ("ru", _) => locale(',', NO_BREAK_SPACE, "dd.mm.yyyy", "₽", true, RU, 1),
            ("zh", "tw") => locale('.', ',', "yyyy/mm/dd", "$", false, ZH, 0),
            ("zh", "hk" | "mo") => locale('.', ',', "dd/mm/yyyy", "HK$", false, ZH, 0),
            ("zh", _) => locale('.', ',', "yyyy/mm/dd", "¥", false, ZH, 1),
            ("ja", _) => locale('.', ',', "yyyy/mm/dd", "¥", false, JA, 0),
            ("hi", _) => Self { grouping: [3, 2], ..locale('.', ',', "dd/mm/yyyy", "₹", false, HI, 0) },
            // O árabe com algarismos ocidentais (o texto do app é que vem da direita).
            ("ar", "sa") => locale('.', ',', "dd/mm/yyyy", "ر.س.", true, AR, 0),
            ("ar", "ae") => locale('.', ',', "dd/mm/yyyy", "د.إ.", true, AR, 1),
            ("ar", "ma") => locale(',', '.', "dd/mm/yyyy", "د.م.", true, AR, 1),
            ("ar", _) => locale('.', ',', "dd/mm/yyyy", "ج.م.", true, AR, 6),
            ("bn", "in") => Self { grouping: [3, 2], ..locale('.', ',', "dd/mm/yyyy", "₹", false, BN, 0) },
            ("bn", _) => Self { grouping: [3, 2], ..locale('.', ',', "dd/mm/yyyy", "৳", true, BN, 0) },
            ("id", _) => locale(',', '.', "dd/mm/yyyy", "Rp", false, ID, 0),
            _ => Self::en_us(),
        }
    }

    /// Os dígitos de um número inteiro (`1234567`) com os separadores de milhar do idioma
    /// (`1.234.567`, `12,34,567`).
    pub fn group_digits(&self, digits: &str) -> String {
        let chars: Vec<char> = digits.chars().collect();
        let (first, rest) = (self.grouping[0].max(1) as usize, self.grouping[1].max(1) as usize);
        if chars.len() <= first {
            return digits.to_string();
        }
        // De trás para frente: o primeiro grupo e depois os seguintes.
        let mut groups: Vec<String> = Vec::new();
        let mut end = chars.len();
        let mut size = first;
        while end > 0 {
            let begin = end.saturating_sub(size);
            groups.push(chars[begin..end].iter().collect());
            end = begin;
            size = rest;
        }
        groups.reverse();
        groups.join(&self.thousand_separator.to_string())
    }

    /// O valor com a moeda no lugar do idioma (`R$ 1.234,56`, `1.234,56 €`).
    pub fn with_currency(&self, amount: &str) -> String {
        if self.currency_after { format!("{amount}\u{00A0}{}", self.currency_symbol) } else { format!("{} {amount}", self.currency_symbol) }
    }
}

pub trait LocaleService {
    fn locale(&self) -> LocaleInfo;
}

/// Um `LocaleInfo` fixo também serve como serviço (útil para escolher o idioma do app).
impl LocaleService for LocaleInfo {
    fn locale(&self) -> LocaleInfo {
        self.clone()
    }
}

/// Eventos de ciclo de vida do aplicativo (importante no mobile).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleEvent {
    Resumed,
    Suspended,
    LowMemory,
    /// A superfície de desenho foi perdida (GPU); é preciso recriar.
    SurfaceLost,
}

/// Arquivos do aplicativo (imagens, áudio, vídeo, fontes) por caminho relativo à pasta
/// do projeto, como `assets/images/logo.png`. No desktop vêm do disco; no Android podem vir
/// de dentro do APK. O `aylis-project` instala um que lê da pasta do projeto.
pub trait ResourceService {
    fn read(&self, path: &str) -> Option<Vec<u8>>;
}

/// Cria forms pelo nome (como o `Application.CreateForm`). O `aylis-project` instala um que
/// carrega os forms do projeto (`forms/*.json`).
pub trait FormFactory {
    /// Cria o form `name` (sem abrir) e devolve o id.
    fn create_form(&mut self, ui: &mut crate::Ui, name: &str) -> Result<crate::ComponentId, String>;
    /// Nomes dos forms que esta fábrica sabe criar.
    fn form_names(&self) -> Vec<String>;
}

/// Opções de um diálogo de arquivo (Abrir/Salvar).
#[derive(Clone, Debug, Default)]
pub struct FileDialogOptions {
    pub title: String,
    /// (nome, extensões sem ponto): `("Imagens", ["png", "jpg"])`.
    pub filters: Vec<(String, Vec<String>)>,
    pub directory: String,
    pub file_name: String,
    /// Salvar em vez de abrir.
    pub save: bool,
    /// Abrir vários.
    pub multiple: bool,
    /// Escolher uma pasta (no lugar de arquivos; com `multiple`, várias). Onde o sistema não
    /// tem (o navegador, o celular), volta vazio, como cancelado.
    pub folder: bool,
    /// O form dono do diálogo (a janela dele fica por baixo, como num modal); `None`: sem dona.
    pub owner: Option<crate::ComponentId>,
}

/// Diálogos de arquivo do sistema. Assíncronos: `done` recebe os caminhos escolhidos
/// (vazio = cancelado), de qualquer thread.
pub trait FileDialogService {
    fn show(&mut self, options: FileDialogOptions, done: Box<dyn FnOnce(Vec<String>) + Send>);
}

/// Uma permissão que o sistema pergunta ao usuário (celular e navegador; no desktop quase
/// tudo já vem liberado).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Permission {
    Camera,
    Microphone,
    /// A localização com o app aberto.
    Location,
    Notifications,
    /// Fotos e vídeos da galeria.
    Photos,
    Contacts,
    Calendar,
    Bluetooth,
}

impl Permission {
    pub const ALL: [Permission; 8] = [
        Permission::Camera,
        Permission::Microphone,
        Permission::Location,
        Permission::Notifications,
        Permission::Photos,
        Permission::Contacts,
        Permission::Calendar,
        Permission::Bluetooth,
    ];

    /// O nome usado nos forms e no código (`camera`, `microphone`...).
    pub fn name(self) -> &'static str {
        match self {
            Permission::Camera => "camera",
            Permission::Microphone => "microphone",
            Permission::Location => "location",
            Permission::Notifications => "notifications",
            Permission::Photos => "photos",
            Permission::Contacts => "contacts",
            Permission::Calendar => "calendar",
            Permission::Bluetooth => "bluetooth",
        }
    }

    pub fn parse(name: &str) -> Option<Permission> {
        let name = name.trim();
        Permission::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(name))
    }

    /// Uma lista separada por `;` (ou `,`); nomes desconhecidos ficam de fora.
    pub fn parse_list(list: &str) -> Vec<Permission> {
        let mut out = Vec::new();
        for p in list.split([';', ',']).filter_map(Permission::parse) {
            if !out.contains(&p) {
                out.push(p);
            }
        }
        out
    }
}

/// A situação de uma permissão.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionState {
    /// Liberada.
    Granted,
    /// Negada (no celular, às vezes só nas configurações do aparelho dá para liberar).
    Denied,
    /// Ainda não perguntada: pedir mostra a pergunta do sistema.
    Prompt,
    /// O aparelho ou o navegador não tem isso.
    Unavailable,
}

impl PermissionState {
    pub fn name(self) -> &'static str {
        match self {
            PermissionState::Granted => "granted",
            PermissionState::Denied => "denied",
            PermissionState::Prompt => "prompt",
            PermissionState::Unavailable => "unavailable",
        }
    }
}

/// Consultar e pedir permissões ao sistema. `done` recebe cada permissão pedida com a
/// resposta, de qualquer thread.
/// As permissões como enum do acesso tipado (o argumento do `Permissions.state`).
impl crate::prop::PropEnum for Permission {
    const NAMES: &'static [&'static str] = &["camera", "microphone", "location", "notifications", "photos", "contacts", "calendar", "bluetooth"];
    fn from_index(index: usize) -> Option<Self> {
        Permission::ALL.get(index).copied()
    }
    fn index(self) -> usize {
        Permission::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }
}

impl crate::prop::PropEnum for PermissionState {
    const NAMES: &'static [&'static str] = &["granted", "denied", "prompt", "unavailable"];
    fn from_index(index: usize) -> Option<Self> {
        [PermissionState::Granted, PermissionState::Denied, PermissionState::Prompt, PermissionState::Unavailable].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

impl crate::prop::PropEnum for Biometry {
    const NAMES: &'static [&'static str] = &["none", "fingerprint", "face", "iris", "any"];
    fn from_index(index: usize) -> Option<Self> {
        [Biometry::None, Biometry::Fingerprint, Biometry::Face, Biometry::Iris, Biometry::Any].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

pub trait PermissionService {
    fn state(&self, permission: Permission) -> PermissionState;
    fn request(&mut self, permissions: Vec<Permission>, done: Box<dyn FnOnce(Vec<(Permission, PermissionState)>) + Send>);
    /// Quem negou: o usuário (`false`) ou a política da empresa (`true`). Só com o estado
    /// `Denied`; `None` onde o sistema não diz.
    fn denied_by_policy(&self, _permission: Permission) -> Option<bool> {
        None
    }
    /// Abre a tela do sistema em que o usuário libera a permissão. `Err` onde não há.
    fn open_settings(&mut self, _permission: Permission) -> Result<(), String> {
        Err(crate::messages::t("As configurações de permissão não existem neste sistema."))
    }
}

/// O tipo de biometria do aparelho.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biometry {
    /// Sem biometria (ou nenhuma cadastrada).
    None,
    Fingerprint,
    Face,
    Iris,
    /// Tem, mas o sistema não diz qual (Windows Hello, a chave do navegador, vários tipos).
    Any,
}

impl Biometry {
    pub fn name(self) -> &'static str {
        match self {
            Biometry::None => "none",
            Biometry::Fingerprint => "fingerprint",
            Biometry::Face => "face",
            Biometry::Iris => "iris",
            Biometry::Any => "any",
        }
    }
}

/// Como terminou a verificação biométrica.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BiometricResult {
    Success,
    /// O usuário desistiu (ou o app foi para o fundo).
    Cancelled,
    /// Não reconheceu, bloqueou por tentativas, sem biometria: o motivo.
    Failed(String),
}

/// A biometria do aparelho (digital, rosto; o Windows Hello). `done` recebe o resultado,
/// de qualquer thread.
pub trait BiometricService {
    fn availability(&self) -> Biometry;
    /// Pede a verificação mostrando `reason`. Com `allow_device_credential`, o PIN ou o
    /// padrão do aparelho também valem.
    fn authenticate(&mut self, reason: &str, allow_device_credential: bool, done: Box<dyn FnOnce(BiometricResult) + Send>);
}

/// Imprimir na impressora do sistema: mostra o diálogo de impressão (impressora, cópias,
/// páginas) e imprime as páginas gravadas. `done` recebe `Ok(true)` (impresso), `Ok(false)`
/// (cancelado) ou o erro, de qualquer thread.
pub trait PrintService {
    fn print(&mut self, title: &str, pages: crate::pages::PageSet, done: Box<dyn FnOnce(Result<bool, String>) + Send>);

    /// A plataforma imprime pelo PDF (abre no visualizador do sistema), e não pelas páginas: o
    /// `Report` monta o PDF pelo provedor e chama [`PrintService::print_pdf`].
    fn wants_pdf(&self) -> bool {
        false
    }

    /// Imprime um PDF pronto (só quando [`PrintService::wants_pdf`]).
    fn print_pdf(&mut self, title: &str, pdf: Vec<u8>, done: Box<dyn FnOnce(Result<bool, String>) + Send>) {
        let _ = (title, pdf);
        done(Err("esta plataforma não imprime PDF".into()));
    }
}

/// Baixar da internet (HTTP GET) sem travar a interface (os blocos do mapa, imagens de
/// um endereço). `done` recebe o corpo da resposta, ou o erro, de qualquer thread: use o
/// [`Poster`](crate::Poster) para voltar à interface.
pub trait HttpService {
    fn get(&mut self, url: &str, done: Box<dyn FnOnce(Result<Vec<u8>, String>) + Send>);
}

/// Uma notificação do sistema (o toast do Windows, a notificação do Android).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemNotification {
    /// Quem notifica (o AppUserModelID no Windows: `empresa.app`).
    pub app_id: String,
    /// O nome que aparece na notificação.
    pub app_name: String,
    pub title: String,
    pub body: String,
    /// Imagem (caminho de um PNG), opcional.
    pub image: String,
    /// A imagem em PNG já lida (dos assets do app, ou um form desenhado); vence `image`.
    pub image_png: Vec<u8>,
    /// Mostrar a imagem grande (embaixo do texto), em vez de miniatura ao lado.
    pub big_image: bool,
    /// Identifica a notificação: mostrar de novo com o mesmo número atualiza a anterior.
    pub id: u32,
    /// Canal (Android 8+): o usuário liga, desliga e escolhe o som por canal.
    pub channel: String,
    pub channel_name: String,
    pub priority: NotificationPriority,
    /// Botões da notificação: (identificador, texto).
    pub actions: Vec<(String, String)>,
    /// Fixa: o usuário não descarta (uma tarefa em andamento).
    pub ongoing: bool,
    /// Barra de progresso (0 a 1); `None`: sem barra.
    pub progress: Option<f32>,
    /// Tela cheia (Android): abre o app por cima de tudo, até da tela de bloqueio (uma
    /// ligação, um alarme). Precisa da permissão `USE_FULL_SCREEN_INTENT`.
    pub full_screen: bool,
    /// O componente que recebe `on_click` e `on_action` quando o usuário toca.
    pub component: Option<crate::ComponentId>,
    /// O caminho do `component` (`frmPrincipal.notificacao`): volta no toque, para achar o
    /// componente mesmo com o app aberto de novo pela notificação.
    pub component_path: String,
    /// O texto do app que volta no toque (`on_click`, `on_action`): qual pedido, qual conversa.
    pub tag: String,
    /// Os campos de texto da notificação (no Windows, o `<input>` do toast).
    pub inputs: Vec<NotificationInput>,
    /// O campo ao lado de cada botão: (id do botão, id do campo). No Windows, o `hint-inputId`.
    pub action_inputs: Vec<(String, String)>,
    /// Os botões que não abrem o app (no Windows, `activationType="background"`): o toque chega
    /// ao app aberto, ou abre o app sem janela pelo ativador (veja [`NotificationActivation`]).
    pub background_actions: Vec<String>,
}

/// Um campo de texto da notificação: o id (o que volta no `on_action`) e a dica.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotificationInput {
    pub id: String,
    pub hint: String,
}

/// O toque numa notificação, como volta da plataforma: qual notificação (o `id` e a `tag` do
/// app), o botão (vazio: o corpo) e os campos preenchidos. `component` é o caminho do componente
/// que mostrou (`frmPrincipal.notificacao`): o app pode ter aberto agora, pelo toque.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotificationActivation {
    pub id: u32,
    pub tag: String,
    pub action: String,
    pub inputs: Vec<(String, String)>,
    pub component: String,
    /// O número do componente neste processo (`ComponentId::to_u64`; 0: nenhum), para quem
    /// mostra sem caminho (as ações do aparelho). Só vale com o app aberto desde que mostrou.
    pub component_id: u64,
    /// O botão é dos que não abrem o app (`background_actions`).
    pub background: bool,
}

impl NotificationActivation {
    /// O texto que vai na notificação e volta no toque (o `launch`/`arguments` do toast):
    /// `aylis-notification?id=1&tag=..&action=..&c=..&bg=1`, com os valores codificados.
    pub fn encode(&self) -> String {
        let mut out = format!("aylis-notification?id={}", self.id);
        for (key, value) in [("tag", &self.tag), ("action", &self.action), ("c", &self.component)] {
            if !value.is_empty() {
                out.push_str(&format!("&{key}={}", percent_encode(value)));
            }
        }
        if self.component_id != 0 {
            out.push_str(&format!("&cid={}", self.component_id));
        }
        if self.background {
            out.push_str("&bg=1");
        }
        out
    }

    /// Lê o texto de [`encode`](Self::encode); `None` se não é de uma notificação do Aylis.
    pub fn decode(text: &str) -> Option<Self> {
        let query = text.strip_prefix("aylis-notification?")?;
        let mut a = NotificationActivation::default();
        for pair in query.split('&') {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            let value = percent_decode(value);
            match key {
                "id" => a.id = value.parse().ok()?,
                "tag" => a.tag = value,
                "action" => a.action = value,
                "c" => a.component = value,
                "cid" => a.component_id = value.parse().unwrap_or(0),
                "bg" => a.background = value == "1",
                _ => {}
            }
        }
        Some(a)
    }

    /// O registro do evento (`NotificationEvent`, em JSON): `id`, `tag`, `action` e `inputs`.
    pub fn event_json(&self) -> String {
        let inputs: Vec<String> = self.inputs.iter().map(|(id, value)| format!("{{\"id\":{},\"value\":{}}}", json_quote(id), json_quote(value))).collect();
        format!(
            "{{\"id\":{},\"tag\":{},\"action\":{},\"component\":{},\"inputs\":[{}]}}",
            self.id,
            json_quote(&self.tag),
            json_quote(&self.action),
            json_quote(&self.component),
            inputs.join(",")
        )
    }
}

/// Os bytes fora de letras, números e `-._~` viram `%XX` (os valores do texto da notificação).
fn percent_encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let hex = |b: u8| (b as char).to_digit(16);
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// O identificador do app nas notificações: o `app_id` dado; vazio, o AppUserModelID do projeto
/// (`publish.windows.app_user_model_id`); sem ele, `aylis.<nome>` derivado do nome do app.
pub fn notification_app_id(explicit: &str, app_name: &str) -> String {
    let explicit = explicit.trim();
    if !explicit.is_empty() {
        return explicit.to_string();
    }
    if let Some(id) = crate::providers::app_user_model_id() {
        return id;
    }
    format!("aylis.{}", app_name.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>())
}

/// O CLSID do ativador das notificações do Windows para o AppUserModelID `app_id` (o
/// `CustomActivator`): o mesmo no app e no instalador, derivado do id (dois FNV-1a de 64 bits,
/// com os bits de versão e variante de um GUID).
pub fn toast_activator_clsid(app_id: &str) -> u128 {
    let fnv = |seed: u64| app_id.trim().to_lowercase().bytes().fold(seed, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    let (high, low) = (fnv(0xcbf2_9ce4_8422_2325), fnv(0x6c62_272e_07bb_0142 ^ 0x4159_4C49_53));
    let mut value = (u128::from(high) << 64) | u128::from(low);
    // Versão 5 (nome) e variante RFC 4122.
    value = (value & !(0xF_u128 << 76)) | (0x5_u128 << 76);
    value = (value & !(0x3_u128 << 62)) | (0x2_u128 << 62);
    value
}

/// O CLSID como o registro escreve: `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`.
pub fn clsid_text(clsid: u128) -> String {
    let h = format!("{clsid:032X}");
    format!("{{{}-{}-{}-{}-{}}}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// O argumento com que o Windows abre o app pelo ativador das notificações (o
/// `LocalServer32`): o app parte sem janela até decidir ([`crate::Ui::fire_notification`]).
pub const TOAST_ACTIVATED_ARG: &str = "--aylis-toast-activated";

/// Importância da notificação (no Android, a do canal: som, vibração, aparecer por cima).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotificationPriority {
    /// Silenciosa, só na lista.
    Low,
    #[default]
    Default,
    /// Aparece por cima do app aberto (heads-up), com som.
    High,
}

impl crate::PropEnum for NotificationPriority {
    const NAMES: &'static [&'static str] = &["low", "default", "high"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Low, Self::Default, Self::High].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Notificações do sistema.
pub trait NotificationService {
    fn notify(&mut self, notification: &SystemNotification) -> Result<(), String>;
    /// Tira a notificação `id` da lista.
    fn cancel(&mut self, id: u32) -> Result<(), String> {
        let _ = id;
        Ok(())
    }
    /// Tira todas as notificações do app da lista.
    fn cancel_all(&mut self) -> Result<(), String> {
        Ok(())
    }
}

/// A mensagem ([`crate::Ui::send_message`]) que o componente dono de uma notificação recebe
/// quando ela é respondida (o corpo ou um botão), antes dos eventos: o `WakeAppAction` deixa de
/// esperar a resposta (o toque já parou, pelo [`RingtoneService`]). `action`: o id do botão
/// (vazio: o corpo).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotificationAnswered {
    pub action: String,
}

impl crate::Ui {
    /// Entrega o toque numa notificação: o componente que mostrou (pelo caminho) recebe
    /// `on_click` (o corpo) ou `on_action` (um botão; quem não tem `on_action` recebe
    /// `on_button` com o id), com o registro `NotificationEvent`. Sem o componente vivo (o form
    /// fechou), ou com `starting` (o app abriu agora pelo toque, sem janela), o `on_notification`
    /// de cada `ApplicationEvents` recebe o mesmo registro e pode recusar a janela: devolve se o
    /// app abre a janela (padrão: abre, menos nos botões que não abrem o app; um handler muda com
    /// `ui.reply("open_window", ..)` ou recusa).
    ///
    /// A resposta para o toque do dono ([`RingtoneService::stop`] pelo caminho dele, mesmo com o
    /// form fechado) e chega ao componente como [`NotificationAnswered`], antes dos eventos.
    pub fn fire_notification(&mut self, a: &NotificationActivation, starting: bool) -> bool {
        let args = crate::EventArgs::Text(a.event_json());
        // Pelo caminho; sem ele, pelo número (só com o app aberto desde que mostrou: aberto agora
        // pelo toque, o número seria de outro componente).
        let by_id = (!starting && a.component_id != 0).then(|| crate::ComponentId::from_u64(a.component_id)).filter(|&c| self.contains(c));
        let component = Some(a.component.as_str()).filter(|p| !p.is_empty()).and_then(|p| self.find_path(p)).or(by_id);
        // O toque do dono para com a resposta (o caminho que o componente usou ao tocar).
        let owner = component.map(|c| self.path_of(c)).unwrap_or_else(|| a.component.clone());
        if !owner.is_empty()
            && let Some(ringtone) = self.services_mut().ringtone.as_mut()
        {
            ringtone.stop(&owner);
        }
        if let Some(c) = component {
            self.send_message(c, &NotificationAnswered { action: a.action.clone() });
            if a.action.is_empty() {
                self.fire(c, "on_click", &args);
            } else if !self.fire(c, "on_action", &args) {
                self.fire(c, "on_button", &crate::EventArgs::Text(a.action.clone()));
            }
        }
        let mut open = !a.background;
        if component.is_none() || starting {
            for app in self.components().filter(|&c| self.class_name(c) == Some("ApplicationEvents")).collect::<Vec<_>>() {
                match self.ask(app, "on_notification", &args) {
                    crate::question::Asked::Answered(answer) => open = !answer.is_refused() && answer.flag("open_window", open),
                    // O backend responde depois: a janela não espera por ele.
                    crate::question::Asked::Deferred(_) => {}
                }
            }
        }
        self.process_events();
        open
    }
}

/// Abrir endereços e outros apps, compartilhar e pedir algo a outro app (o componente
/// `AppLink`). O que a plataforma não tem responde com o motivo.
pub trait LinkService {
    /// Abre o endereço no app que cuida dele (o navegador, o e-mail, o mapa, o discador).
    fn open_url(&mut self, url: &str) -> Result<(), String>;
    /// Abre outro app: o pacote no Android, o executável ou o nome registrado no desktop.
    fn open_app(&mut self, app: &str) -> Result<(), String> {
        Err(format!("abrir outro app não existe aqui ({app})"))
    }
    /// Compartilha texto e arquivos pela folha do sistema.
    fn share(&mut self, text: &str, files: &[String]) -> Result<(), String> {
        let _ = (text, files);
        Err("compartilhar não existe aqui".into())
    }
    /// Pede `action` a outro app (uma `Intent` do Android com `data`): `done` recebe o que ele
    /// devolveu, de qualquer thread.
    fn request(&mut self, action: &str, data: &str, done: Box<dyn FnOnce(Result<String, String>) + Send>) {
        let _ = data;
        done(Err(format!("pedir a outro app não existe aqui ({action})")));
    }
    /// Se registra prefixos em execução (o Windows e o Linux); nas outras plataformas, quem
    /// registra é a publicação, e o `UrlScheme` só recebe.
    fn can_register_schemes(&self) -> bool {
        false
    }
    /// Registra o prefixo (`meuapp`, já conferido por [`check_scheme`]) para abrir este app:
    /// `meuapp://...` chamado por qualquer programa abre o app com o endereço (o componente
    /// `UrlScheme`). Onde só a publicação registra (macOS, iOS, Android), `Err`.
    fn register_scheme(&mut self, scheme: &str, description: &str) -> Result<(), String> {
        let _ = description;
        Err(format!("registrar o prefixo {scheme}:// em execução não existe aqui (vai na publicação)"))
    }
    /// Tira o registro do prefixo, se for deste app.
    fn unregister_scheme(&mut self, scheme: &str) -> Result<(), String> {
        Err(format!("tirar o registro do prefixo {scheme}:// não existe aqui"))
    }
    /// Se o prefixo abre este app.
    fn scheme_registered(&mut self, scheme: &str) -> bool {
        let _ = scheme;
        false
    }
    /// Se o prefixo abre outro programa que ainda existe (o `register_mode = if_missing` do
    /// `UrlScheme` não toma o lugar dele). Onde não se sabe, `false`.
    fn scheme_taken(&mut self, scheme: &str) -> bool {
        let _ = scheme;
        false
    }
    /// Passa a receber os links que outra cópia do app repassar (o app já aberto, chamado de
    /// novo por um link): `on_link` recebe o endereço, de qualquer thread.
    fn receive_links(&mut self, on_link: Box<dyn Fn(String) + Send>) {
        let _ = on_link;
    }
}

/// Os prefixos que um app não registra: os da web, os do sistema e os que rodam código.
const RESERVED_SCHEMES: &[&str] = &[
    "http", "https", "file", "ftp", "ftps", "mailto", "tel", "sms", "data", "javascript", "vbscript", "about", "blob", "ws", "wss", "shell", "search",
    "search-ms", "res", "its", "mk", "hcp", "callto", "news", "nntp", "telnet", "ldap", "ssh", "sftp", "smb", "git", "magnet", "steam", "zoommtg",
];

/// Confere o prefixo de um `UrlScheme` e devolve em minúsculas: letra, depois letras,
/// números, `+`, `-` ou `.` (o esquema de URL), de 3 a 64 caracteres, fora dos do sistema
/// (`http`, `file`, `ms-*`...).
pub fn check_scheme(scheme: &str) -> Result<String, String> {
    let s = scheme.trim().trim_end_matches("://").trim_end_matches(':').to_ascii_lowercase();
    let valid = s.len() >= 3
        && s.len() <= 64
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '-' | '.'));
    if !valid {
        return Err(crate::messages::tf("prefixo inválido: {0} (letras, números, + - ., de 3 a 64)", &[&scheme]));
    }
    if RESERVED_SCHEMES.contains(&s.as_str()) || s.starts_with("ms-") || s.starts_with("microsoft") || s.starts_with("windows") {
        return Err(crate::messages::tf("o prefixo {0} é do sistema", &[&s]));
    }
    Ok(s)
}

/// Os links que abriram o app (a linha de comando), até um `UrlScheme` do prefixo pegar: o
/// form ainda nem existe quando o app abre. Separados da fila do `AppLink`, que pega todos.
static STARTUP_LINKS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// A plataforma guarda o link que abriu o app.
pub fn push_startup_link(url: String) {
    if let Ok(mut list) = STARTUP_LINKS.lock() {
        list.push(url);
    }
}

/// Tira os links que abriram o app com o prefixo `scheme` (já em minúsculas).
pub fn take_startup_links(scheme: &str) -> Vec<String> {
    let Ok(mut list) = STARTUP_LINKS.lock() else { return Vec::new() };
    let (mine, rest): (Vec<String>, Vec<String>) = std::mem::take(&mut *list).into_iter().partition(|url| link_scheme(url).as_deref() == Some(scheme));
    *list = rest;
    mine
}

/// O prefixo de um endereço, em minúsculas (`MeuApp://x` → `meuapp`).
pub fn link_scheme(url: &str) -> Option<String> {
    let (scheme, _) = url.split_once(':')?;
    (!scheme.is_empty()).then(|| scheme.to_ascii_lowercase())
}

/// Os sensores do aparelho (os componentes da categoria "Dispositivo").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sensor {
    /// `[latitude, longitude, precisão em metros, altitude, velocidade em m/s]`.
    Location,
    /// `[carga de 0 a 1, carregando 0/1]`.
    Battery,
    /// `[conectado 0/1, tipo: 0 nenhum, 1 Wi-Fi, 2 celular, 3 cabo, 4 outro]`.
    Network,
    /// A aceleração com a gravidade, em m/s²: `[x, y, z]`.
    Motion,
    /// `[rumo em graus, 0 = norte]`.
    Compass,
    /// `[distância em cm, perto 0/1]`.
    Proximity,
    /// `[lux]`.
    Light,
}

/// Lê os sensores do aparelho. A plataforma guarda a última leitura de cada um (os
/// componentes consultam num timer) e só mede os ligados (bateria e rede valem sempre).
pub trait SensorService {
    /// O aparelho tem esse sensor.
    fn available(&self, sensor: Sensor) -> bool;
    /// Começa ou para de medir (a localização pede a permissão na primeira vez).
    fn set_active(&mut self, sensor: Sensor, on: bool);
    /// A última leitura (`None`: ainda não mediu).
    fn read(&mut self, sensor: Sensor) -> Option<Vec<f64>>;
    /// Vibra por `ms` milissegundos; `false` se o aparelho não vibra.
    fn vibrate(&mut self, ms: u32) -> bool {
        let _ = ms;
        false
    }
}

/// Os botões de um controle de jogo (o componente `Gamepad`), com os nomes do Xbox; no
/// PlayStation, `a` = ✕, `b` = ○, `x` = □ e `y` = △. O bit `i` de [`GamepadState::buttons`]
/// é o botão `GAMEPAD_BUTTONS[i]`.
pub const GAMEPAD_BUTTONS: [&str; 17] =
    ["a", "b", "x", "y", "lb", "rb", "lt", "rt", "back", "start", "l3", "r3", "up", "down", "left", "right", "guide"];

/// Um controle de jogo conectado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GamepadState {
    pub name: String,
    /// Os botões apertados (um bit por nome de [`GAMEPAD_BUTTONS`]).
    pub buttons: u32,
    /// `[esquerdo x, esquerdo y, direito x, direito y, gatilho esquerdo, gatilho direito]`:
    /// os analógicos de -1 a 1 (y positivo para baixo, como na tela), os gatilhos de 0 a 1.
    pub axes: [f32; 6],
    /// Os botões apertados que não são de um controle padrão (um joystick, um volante, uma
    /// pedaleira, um painel de botões): o número de cada um, de 1 em diante, em ordem. O
    /// componente os chama de `button_1`, `button_2`...
    pub other_buttons: Vec<u32>,
    /// Os eixos que não são de um controle padrão (o manche, o acelerador, o leme), de -1 a 1,
    /// na ordem do aparelho. O componente os chama de `axis(1)`, `axis(2)`...
    pub other_axes: Vec<f32>,
}

impl GamepadState {
    /// Marca o botão pelo nome (os da plataforma usam ao montar o estado).
    pub fn set_button(&mut self, name: &str, down: bool) {
        if let Some(i) = GAMEPAD_BUTTONS.iter().position(|b| *b == name) {
            if down {
                self.buttons |= 1 << i;
            } else {
                self.buttons &= !(1 << i);
            }
        }
    }

    pub fn pressed(&self, name: &str) -> bool {
        if let Some(n) = other_button_number(name) {
            return self.other_buttons.contains(&n);
        }
        GAMEPAD_BUTTONS.iter().position(|b| *b == name).is_some_and(|i| self.buttons & (1 << i) != 0)
    }

    /// Os nomes de todos os botões apertados agora: os do controle padrão e depois os outros
    /// (`button_3`).
    pub fn pressed_names(&self) -> Vec<String> {
        let standard = GAMEPAD_BUTTONS.iter().enumerate().filter(|(i, _)| self.buttons & (1 << i) != 0).map(|(_, b)| (*b).to_string());
        standard.chain(self.other_buttons.iter().map(|n| other_button_name(*n))).collect()
    }
}

/// O nome de um botão fora do controle padrão: `button_<número>`.
pub fn other_button_name(number: u32) -> String {
    format!("button_{number}")
}

/// O número de um `button_<número>` (de 1 em diante).
pub fn other_button_number(name: &str) -> Option<u32> {
    name.strip_prefix("button_").and_then(|n| n.parse().ok()).filter(|&n| n >= 1)
}

/// Os controles de jogo (o componente `Gamepad`). O componente consulta a cada quadro.
pub trait GamepadService {
    /// Os controles conectados agora, na ordem em que entraram.
    fn pads(&mut self) -> Vec<GamepadState>;
    /// Vibra o controle `index` com a força (0 a 1) por `ms`; `false` se ele não vibra.
    fn rumble(&mut self, index: usize, strength: f32, ms: u32) -> bool {
        let _ = (index, strength, ms);
        false
    }
}

/// Ligações e a tela de bloqueio (os componentes `Phone` e `LockScreen`; hoje, o Android).
pub trait PhoneService {
    /// Abre o discador com o número (sem permissão).
    fn dial(&mut self, number: &str) -> Result<(), String>;
    /// Liga direto (a permissão `CALL_PHONE`, pedida na primeira vez).
    fn call(&mut self, number: &str) -> Result<(), String>;
    /// Acompanha o estado das chamadas (`READ_PHONE_STATE`).
    fn watch(&mut self, on: bool);
    /// O estado agora (`idle`, `ringing`, `dialing`, `active`, `holding`) e o número (quando o
    /// sistema informa).
    fn state(&mut self) -> (String, String);
    /// O modo "app de telefone": pede para ser o discador padrão (o `InCallService`).
    fn request_dialer(&mut self) -> Result<(), String> {
        Err("não existe aqui".into())
    }
    /// No modo "app de telefone": atender, recusar, desligar.
    fn answer(&mut self) -> bool {
        false
    }
    fn reject(&mut self) -> bool {
        false
    }
    fn hang_up(&mut self) -> bool {
        false
    }
    /// As últimas `max` chamadas (`READ_CALL_LOG`): `número|tipo|quando|segundos` por linha.
    fn history(&mut self, max: u32) -> Result<String, String> {
        let _ = max;
        Err("não existe aqui".into())
    }
    /// O form sobre a tela de bloqueio e acender a tela ao abrir.
    fn lock_screen(&mut self, show_when_locked: bool, turn_screen_on: bool);
    /// Pede ao sistema para destravar (o usuário confirma).
    fn dismiss_keyguard(&mut self);
}

/// O serviço em primeiro plano do sistema (o Android: a notificação fixa que mantém o
/// processo vivo com a tela fechada). `kind`: o tipo do Android 14+ (`dataSync`, `location`,
/// `mediaPlayback`, `connectedDevice`...); `keep_alive`: o sistema reinicia o serviço (e no
/// boot) e o app pede a isenção da otimização de bateria.
pub trait BackgroundHost {
    fn start(&mut self, title: &str, text: &str, kind: &str, keep_alive: bool) -> Result<(), String>;
    fn stop(&mut self);
}

/// O que chega de fora para o app: um link que abriu o app (`on_link`) ou algo que outro
/// app compartilhou com ele (`on_shared`: o texto, ou os arquivos separados por `;`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Incoming {
    Link(String),
    Shared(String),
}

static INCOMING: std::sync::Mutex<Vec<Incoming>> = std::sync::Mutex::new(Vec::new());

/// A plataforma entrega o que chegou de fora (de qualquer thread). Fica guardado até um
/// `AppLink` pegar: o app aberto pelo próprio link ainda nem criou o form.
pub fn push_incoming(item: Incoming) {
    if let Ok(mut list) = INCOMING.lock() {
        list.push(item);
    }
    if let Ok(wakers) = INCOMING_WAKERS.lock() {
        for wake in wakers.iter() {
            wake();
        }
    }
}

/// Quem quer saber quando algo chega de fora (o `AppLink`, pelo [`Poster`](crate::Poster) da
/// tela dele): avisado a cada [`push_incoming`], sem ficar olhando a fila de tempos em tempos.
static INCOMING_WAKERS: std::sync::Mutex<Vec<Box<dyn Fn() + Send>>> = std::sync::Mutex::new(Vec::new());

/// Pede o aviso de [`push_incoming`] (de qualquer thread). O aviso fica para sempre: quem
/// recebe confere se ainda existe.
pub fn on_incoming(wake: impl Fn() + Send + 'static) {
    if let Ok(mut wakers) = INCOMING_WAKERS.lock() {
        wakers.push(Box::new(wake));
    }
}

/// Tira da fila o que chegou de fora (o `AppLink` chama).
pub fn take_incoming() -> Vec<Incoming> {
    INCOMING.lock().map(|mut list| std::mem::take(&mut *list)).unwrap_or_default()
}

/// Desenho fora da tela: o `Ui` pinta um componente numa imagem (a notificação com "um
/// form inteiro", capturas). A plataforma fornece com o renderizador dela.
pub trait OffscreenService {
    /// `width` x `height` em unidades lógicas, multiplicadas por `scale` em pixels.
    fn render_png(&self, width: u32, height: u32, scale: f32, background: crate::Color, paint: &mut dyn FnMut(&mut dyn crate::Canvas)) -> Option<Vec<u8>>;

    /// Os pixels RGBA (4 bytes por pixel, linha a linha, sem pré-multiplicar) de `width` x
    /// `height` **pixels**, com `scale` pixels por unidade no canvas: o mesmo desenho do
    /// `render_png`, sem codificar (o recorte de um print, `Ui::render_rgba`). `None`: o
    /// serviço não sabe.
    fn render_rgba(&self, _width: u32, _height: u32, _scale: f32, _background: crate::Color, _paint: &mut dyn FnMut(&mut dyn crate::Canvas)) -> Option<Vec<u8>> {
        None
    }

    /// Os pixels RGBA (opacos) de `width` x `height` (em pixels, escala 1): inteiro, ou só
    /// `area` repintada por cima de `previous` (do mesmo tamanho), o mesmo caminho da janela
    /// quando repinta por parte. A conferência da pintura por parte dos componentes usa
    /// (`aylis::headless::Headless::check_partial_paint`). `None`: o serviço não sabe.
    fn render_area_rgba(
        &self,
        _width: u32,
        _height: u32,
        _background: crate::Color,
        _over: Option<(&[u8], crate::geometry::RectF)>,
        _paint: &mut dyn FnMut(&mut dyn crate::Canvas),
    ) -> Option<Vec<u8>> {
        None
    }
}

/// O que a janela de um form mostra de verdade, com as vistas nativas por cima (o WebView,
/// que o desenho fora da tela não tem). O relatório do Tabernáculo, W10.
pub trait WindowCaptureService {
    /// A área do form em pixels RGBA (largura, altura, pixels); `None` sem janela aberta.
    fn capture(&mut self, form: crate::ComponentId) -> Option<(u32, u32, Vec<u8>)>;
}

/// O que a plataforma sabe da área de trabalho fora das janelas do app: o mouse na tela, a
/// janela do app sob um ponto, os "Efeitos de transparência" e a imagem de um monitor. Tudo em
/// pixels físicos da área de trabalho, como os [`Monitor`](crate::monitors::Monitor)s. O que o
/// sistema não informa fica no padrão: `None` (Wayland, celular, navegador).
pub trait DesktopService {
    /// O mouse na tela (pixels físicos), também fora das janelas do app.
    fn cursor_position(&self) -> Option<(i32, i32)> {
        None
    }
    /// O form do app à vista no ponto (pixels físicos), pela ordem real das janelas: `None` se
    /// a janela de cima é de outro programa, está minimizada, ou o sistema não diz.
    fn form_at(&self, _x: i32, _y: i32) -> Option<crate::ComponentId> {
        None
    }
    /// Os "Efeitos de transparência" do sistema ligados (`None`: o sistema não informa).
    fn transparency(&self) -> Option<bool> {
        None
    }
    /// A imagem do monitor (pixels físicos `x, y, largura, altura` da área dele), reduzida
    /// para no máximo `max_width` de largura (0: inteira). `done` pode ser chamado em outra
    /// thread, depois de o sistema perguntar ao usuário; recusado ou sem o recurso, o erro.
    fn capture_monitor(&mut self, _area: (i32, i32, u32, u32), _max_width: u32, done: Box<dyn FnOnce(Result<crate::Image, String>) + Send>) {
        done(Err(crate::messages::t("A captura da tela não existe neste sistema.")));
    }
    /// A sessão do usuário agora: bloqueada e conectada (`None`: o sistema não informa; só o
    /// Windows informa).
    fn session_state(&self) -> Option<(bool, bool)> {
        None
    }
    /// O app abre sozinho quando o usuário entra no sistema (veja [`Ui::start_with_login`](crate::Ui::start_with_login)).
    fn start_with_login(&self) -> bool {
        false
    }
    /// Liga ou desliga a abertura do app com o login.
    fn set_start_with_login(&mut self, _on: bool) -> Result<(), String> {
        Err(crate::messages::t("Iniciar com o sistema não existe nesta plataforma."))
    }
    /// Liga a abertura do app com o login com estes argumentos (cada um inteiro, sem shell), ou
    /// desliga.
    fn set_start_with_login_args(&mut self, on: bool, args: &[String]) -> Result<(), String> {
        if args.is_empty() { self.set_start_with_login(on) } else { Err(crate::messages::t("Iniciar com o sistema não existe nesta plataforma.")) }
    }
    /// Solta a trava da instância única (veja [`Ui::release_single_instance`](crate::Ui::release_single_instance)).
    fn release_single_instance(&mut self) {}
    /// O Caps Lock, o Num Lock e o Scroll Lock agora, fora de um evento de tecla (veja
    /// [`Ui::lock_keys`](crate::Ui::lock_keys)); `None`: o sistema não informa.
    fn lock_keys(&self) -> Option<crate::LockKeys> {
        None
    }
    /// Há quantos segundos ninguém mexe no computador, em qualquer programa (`None`: o
    /// sistema não informa).
    fn idle_seconds(&self) -> Option<f64> {
        None
    }
    /// O "não perturbe" do sistema agora (`None`: o sistema não informa).
    fn do_not_disturb(&self) -> Option<bool> {
        None
    }
    /// Começa a arrastar `paths` para fora da janela (o arrasto do sistema: soltar no Explorer,
    /// no e-mail). Volta quando o arrasto termina: `true` se alguém aceitou. O laço da tela
    /// continua rodando enquanto isso (os vídeos e os timers).
    fn drag_files(&mut self, _form: crate::ComponentId, _paths: &[String]) -> Result<bool, String> {
        Err(crate::messages::t("Arrastar arquivos para fora não existe neste sistema."))
    }
}

/// Quantas instâncias do app podem rodar (o `single_instance` do projeto).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SingleInstance {
    /// Quantas abrirem.
    #[default]
    Off,
    /// Uma por usuário (outro usuário da mesma máquina abre a dele).
    User,
    /// Uma na máquina: a de outro usuário também impede (e não recebe os argumentos, que só
    /// vão a quem é do mesmo usuário).
    Machine,
}

impl crate::prop::PropEnum for SingleInstance {
    const NAMES: &'static [&'static str] = &["off", "user", "machine"];
    fn from_index(i: usize) -> Option<Self> {
        [SingleInstance::Off, SingleInstance::User, SingleInstance::Machine].get(i).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

impl SingleInstance {
    /// O valor do projeto: vazio e o que não é um dos nomes são `off`.
    pub fn parse(text: &str) -> Self {
        <Self as crate::prop::PropEnum>::from_name(text.trim()).unwrap_or_default()
    }
}

/// O que a segunda abertura faz quando o app já está aberto (o `single_instance_second` do
/// projeto).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SecondInstance {
    /// Entrega os argumentos à primeira, que vem para a frente (o `on_second_instance`), e sai.
    #[default]
    Forward,
    /// Sai calada: não entrega nada e não traz a primeira para a frente.
    Quiet,
}

impl crate::prop::PropEnum for SecondInstance {
    const NAMES: &'static [&'static str] = &["forward", "quiet"];
    fn from_index(i: usize) -> Option<Self> {
        [SecondInstance::Forward, SecondInstance::Quiet].get(i).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

impl SecondInstance {
    /// O valor do projeto: vazio e o que não é um dos nomes são `forward`.
    pub fn parse(text: &str) -> Self {
        <Self as crate::prop::PropEnum>::from_name(text.trim()).unwrap_or_default()
    }
}

impl crate::Ui {
    /// Outra abertura do app (com `single_instance`) entregou os argumentos dela e saiu: o
    /// `on_second_instance` de cada `ApplicationEvents` recebe a lista (`EventArgs::List`, cada
    /// argumento inteiro) **antes** de a janela vir para a frente, e pode recusar (o erro do
    /// handler, ou `ui.refuse("")`): o app que trata a abertura sem mostrar nada. Sem recusa, a
    /// janela ativa (ou a principal) vem para a frente, como o `Show` (a escondida na bandeja
    /// também aparece). O handler do backend, que responde depois, também recusa: a janela
    /// espera a resposta. Os argumentos vêm de outro processo do mesmo usuário: o app valida o
    /// que usa.
    pub fn fire_second_instance(&mut self, args: Vec<String>) {
        self.fire_second_instance_with_token(args, None);
    }

    /// Como [`fire_second_instance`](Self::fire_second_instance), com o token de ativação que a
    /// outra abertura trouxe (no Wayland, o `XDG_ACTIVATION_TOKEN` dela): sem recusa, a janela
    /// aparece (o `Show`) e vem para a frente com ele (o
    /// [`BringToFront`](crate::WindowCommand::BringToFront)), porque o compositor só dá o foco
    /// a quem tem um token. Sem token, só o `Show`.
    pub fn fire_second_instance_with_token(&mut self, args: Vec<String>, activation_token: Option<String>) {
        use std::cell::Cell;
        use std::rc::Rc;
        let token = activation_token.filter(|t| !t.trim().is_empty());
        self.extension::<SecondInstanceArgs>().0 = args.clone();
        let list = crate::EventArgs::List(args);
        let mut show = true;
        let mut deferred = Vec::new();
        for app in self.components().filter(|&c| self.class_name(c) == Some("ApplicationEvents")).collect::<Vec<_>>() {
            match self.ask(app, "on_second_instance", &list) {
                crate::question::Asked::Answered(answer) => show &= !answer.is_refused(),
                crate::question::Asked::Deferred(token) => deferred.push(token),
            }
        }
        if !show {
            return self.process_events();
        }
        if deferred.is_empty() {
            self.show_for_second_instance(token);
            return self.process_events();
        }
        // Mostra quando a última resposta chegar, se nenhuma recusou.
        let left = Rc::new(Cell::new(deferred.len()));
        let refused = Rc::new(Cell::new(false));
        for question in deferred {
            let (left, refused, token) = (left.clone(), refused.clone(), token.clone());
            self.on_answer(question, move |ui, answer| {
                refused.set(refused.get() || answer.is_refused());
                left.set(left.get() - 1);
                if left.get() == 0 && !refused.get() {
                    ui.show_for_second_instance(token);
                }
            });
        }
        self.process_events();
    }

    /// A janela ativa (ou a principal) vem para a frente, pela outra abertura do app: o `Show`
    /// e, com o token de ativação da outra abertura, o `BringToFront` que o usa (o Wayland).
    fn show_for_second_instance(&mut self, activation_token: Option<String>) {
        if let Some(form) = self.active_form().or_else(|| self.main_form()).filter(|f| self.is_open(*f)) {
            self.window_command(form, crate::WindowCommand::Show);
            if let Some(token) = activation_token {
                self.set_activation_token(&token);
                self.window_command(form, crate::WindowCommand::BringToFront);
            }
        }
    }

    /// Na segunda abertura, a lista que vai para a primeira no lugar dos argumentos da linha
    /// de comando (veja [`send_to_first_instance`]).
    pub fn send_to_first_instance(&mut self, args: Vec<String>) {
        send_to_first_instance(args);
    }
}

/// O que a segunda abertura repassa à primeira ([`send_to_first_instance`]).
static FIRST_INSTANCE_ARGS: std::sync::Mutex<Option<Vec<String>>> = std::sync::Mutex::new(None);

/// A segunda abertura do app (`single_instance`) repassa `args` à primeira, no lugar dos
/// argumentos da linha de comando: chame antes do `run` (em Rust) ou no `on_create` de um
/// DataModule do início (o `send_to_first_instance` do `ApplicationEvents`, nas outras
/// linguagens). Na primeira abertura, não faz nada.
pub fn send_to_first_instance(args: Vec<String>) {
    if let Ok(mut a) = FIRST_INSTANCE_ARGS.lock() {
        *a = Some(args);
    }
}

/// A lista que a segunda abertura repassa: a do [`send_to_first_instance`], se o app deu.
pub fn first_instance_args() -> Option<Vec<String>> {
    FIRST_INSTANCE_ARGS.lock().ok().and_then(|a| a.clone())
}

/// Os argumentos da última outra abertura do app ([`Ui::second_instance_args`](crate::Ui::second_instance_args)).
#[derive(Default)]
struct SecondInstanceArgs(Vec<String>);

impl crate::Ui {
    /// Os argumentos da última outra abertura do app (os mesmos do `on_second_instance`).
    /// Vazio antes da primeira.
    pub fn second_instance_args(&self) -> &[String] {
        self.extension_ref::<SecondInstanceArgs>().map_or(&[], |a| a.0.as_slice())
    }

    /// Solta a trava da instância única (o `single_instance` do projeto) antes de o app relançar
    /// a si mesmo (a atualização que troca o exe e abre o novo): a nova abertura passa a ser a
    /// primeira, e esta deixa de receber os argumentos das outras. Sem a trava (ou fora do
    /// desktop), não faz nada.
    pub fn release_single_instance(&mut self) {
        if let Some(d) = self.services_mut().desktop.as_mut() {
            d.release_single_instance();
        }
    }

    /// O app abre sozinho quando o usuário entra no sistema: no Windows, o valor do app na
    /// chave `Run` do usuário apontando para este exe; no Linux, o `.desktop` no
    /// `~/.config/autostart`; no macOS, o agente de login em `~/Library/LaunchAgents`. No
    /// celular e no navegador, `false`.
    pub fn start_with_login(&self) -> bool {
        self.services().desktop.as_ref().is_some_and(|d| d.start_with_login())
    }

    /// Liga ou desliga a abertura do app com o login (veja [`Ui::start_with_login`]). A
    /// decisão é do app (uma opção nas preferências dele); o Aylis só grava. O erro diz por que
    /// não deu (no celular e no navegador, o recurso não existe). Vale com o app aberto (nos
    /// handlers: os serviços da plataforma entram no `run`); antes dele, em Rust, o
    /// `aylis::start_with_login(on)`.
    pub fn set_start_with_login(&mut self, on: bool) -> Result<(), String> {
        match self.services_mut().desktop.as_mut() {
            Some(d) => d.set_start_with_login(on),
            None => Err(crate::messages::t("Iniciar com o sistema não existe nesta plataforma.")),
        }
    }

    /// Como o [`set_start_with_login`](Self::set_start_with_login), com os argumentos com que o
    /// sistema abre o app (`--minimizado`): cada um vai inteiro, escapado para o lugar onde é
    /// gravado (a linha do `Run` no Windows, o `Exec` do `.desktop`, o `ProgramArguments` do
    /// macOS), sem passar por um shell.
    pub fn set_start_with_login_args(&mut self, on: bool, args: &[String]) -> Result<(), String> {
        match self.services_mut().desktop.as_mut() {
            Some(d) => d.set_start_with_login_args(on, args),
            None => Err(crate::messages::t("Iniciar com o sistema não existe nesta plataforma.")),
        }
    }
}

/// Conjunto de serviços fornecidos pela plataforma. Todos são opcionais.
#[derive(Default)]
pub struct Services {
    /// O mouse fora das janelas, a janela sob um ponto, a transparência e a captura de um
    /// monitor ([`DesktopService`]).
    pub desktop: Option<Box<dyn DesktopService>>,
    /// A captura da janela (a foto com o WebView).
    pub window_capture: Option<Box<dyn WindowCaptureService>>,
    pub offscreen: Option<Box<dyn OffscreenService>>,
    pub window: Option<Box<dyn WindowService>>,
    pub timer: Option<Box<dyn TimerService>>,
    pub clipboard: Option<Box<dyn ClipboardService>>,
    /// O que foi copiado por último, para o que a plataforma não guarda ([`crate::clipboard`]).
    pub clipboard_local: crate::clipboard::LocalClipboard,
    /// O armazenamento local do app (o componente `LocalStorage`); sem ele, o
    /// [`crate::storage`] guarda só na memória, até o app fechar.
    pub storage: Option<Box<dyn StorageService>>,
    pub storage_memory: crate::storage::MemoryStorage,
    pub cursor: Option<Box<dyn CursorService>>,
    pub screen: Option<Box<dyn ScreenService>>,
    pub text_input: Option<Box<dyn TextInputService>>,
    pub locale: Option<Box<dyn LocaleService>>,
    pub text: Option<Box<dyn TextService>>,
    pub resources: Option<Box<dyn ResourceService>>,
    pub forms: Option<Box<dyn FormFactory>>,
    pub file_dialogs: Option<Box<dyn FileDialogService>>,
    /// Consultar e pedir permissões (câmera, localização...): o componente `Permissions`.
    pub permissions: Option<Box<dyn PermissionService>>,
    /// Digital, rosto, Windows Hello: o componente `Biometrics`.
    pub biometrics: Option<Box<dyn BiometricService>>,
    pub http: Option<Box<dyn HttpService>>,
    pub notifications: Option<Box<dyn NotificationService>>,
    /// Abrir endereços e apps, compartilhar: o componente `AppLink`.
    pub links: Option<Box<dyn LinkService>>,
    /// Localização, bateria, rede, movimento, bússola, proximidade, luz e vibração.
    pub sensors: Option<Box<dyn SensorService>>,
    /// O serviço em primeiro plano (o `BackgroundService`); sem ele, a lógica roda enquanto o
    /// app roda.
    pub background: Option<Box<dyn BackgroundHost>>,
    /// Ligações e tela de bloqueio (`Phone`, `LockScreen`).
    pub phone: Option<Box<dyn PhoneService>>,
    /// Controles de jogo (`Gamepad`).
    pub gamepads: Option<Box<dyn GamepadService>>,
    pub printer: Option<Box<dyn PrintService>>,
    /// O PDF padrão (o `Report` sem provedor ligado, a impressão fora do Windows): o
    /// `aylis-providers` põe o dele ao registrar as classes. Sem ele, exportar PDF é um erro.
    pub pdf: Option<Box<dyn crate::providers::PdfProvider>>,
    /// Os leitores padrão do `DocViewer` sem provedor ligado (o PDF, as planilhas e os textos):
    /// o `aylis-providers` põe os dele ao registrar. Sem eles, o formato não é suportado.
    pub paged_document: Option<Box<dyn crate::providers::PagedDocumentProvider>>,
    pub spreadsheet: Option<Box<dyn crate::providers::SpreadsheetProvider>>,
    pub text_document: Option<Box<dyn crate::providers::TextDocumentProvider>>,
    /// Correção e sugestão de texto dos campos (`spellcheck`, `autocomplete`): o motor
    /// nativo da plataforma, ou outro que o app ponha no lugar ([`crate::textassist`]).
    pub text_assist: Option<Box<dyn crate::textassist::TextAssist>>,
    /// Tags NFC (`Nfc`).
    pub nfc: Option<Box<dyn NfcService>>,
    /// Bluetooth BLE e clássico (`Bluetooth`).
    pub bluetooth: Option<Box<dyn BluetoothService>>,
    /// Notificações push (`PushNotifications`): FCM, APNs, Web Push, WNS, UnifiedPush.
    pub push: Option<Box<dyn PushService>>,
    /// Os controles de mídia do sistema (`MediaSession`): o SMTC do Windows, o MPRIS do Linux,
    /// o Media Session do navegador, o `MPNowPlayingInfoCenter` do macOS e do iOS.
    pub media_session: Option<Box<dyn MediaSessionService>>,
    /// As ações do aparelho (`WakeAppAction`, `NotifyAction`) e as regras do `PushTrigger`
    /// executadas pela plataforma, também com o app fechado. Sem ele, os componentes fazem o
    /// que dá com o app aberto (mostrar o form, a notificação comum).
    pub actions: Option<Box<dyn ActionService>>,
    /// O toque que repete até a resposta (o `WakeAppAction` sem o [`ActionService`]): o do
    /// `aylis-media`. Sem ele, a ação avisa sem tocar.
    pub ringtone: Option<Box<dyn RingtoneService>>,
    /// Automação OLE dos programas instalados (o `OleObject`): só no Windows.
    pub ole: Option<Box<dyn OleService>>,
    /// O WMI do Windows (o `WmiQuery`): consultas e eventos do sistema.
    pub wmi: Option<Box<dyn WmiService>>,
}

/// Uma tag NFC encostada.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NfcTag {
    /// O id em hexadecimal com dois pontos (`04:A2:1B:...`; [`crate::ndef::id_text`]).
    pub id: String,
    /// A tecnologia (`NfcA`, `MifareUltralight`, `IsoDep`...), como a plataforma informa.
    pub tech: String,
    /// A mensagem NDEF (vazia numa tag sem NDEF).
    pub records: Vec<crate::ndef::NdefRecord>,
    /// Dá para gravar nela.
    pub writable: bool,
}

/// O que o [`NfcService`] tem para contar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NfcEvent {
    Tag(NfcTag),
    /// A gravação pedida terminou.
    Written,
    Error(String),
}

/// Ler e gravar tags NFC (o componente `Nfc`). O componente consulta [`NfcService::poll`]
/// num timer; ler só funciona com o app na frente.
pub trait NfcService {
    /// Há NFC aqui (o aparelho tem, ou há um leitor USB ligado).
    fn available(&self) -> bool;
    /// O NFC está ligado (no Android dá para desligar nas configurações).
    fn enabled(&self) -> bool {
        self.available()
    }
    /// Começa ou para de ler as tags que encostarem.
    fn set_reading(&mut self, on: bool);
    /// Grava a mensagem NDEF ([`crate::ndef::encode`]) na próxima tag que encostar; o
    /// resultado chega como [`NfcEvent::Written`] ou [`NfcEvent::Error`].
    fn write(&mut self, message: Vec<u8>);
    /// Desiste da gravação pendente.
    fn cancel_write(&mut self) {}
    /// O que aconteceu desde a última consulta.
    fn poll(&mut self) -> Vec<NfcEvent>;
}

/// Um aparelho Bluetooth achado.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BleDevice {
    /// O endereço (Android, Windows, Linux) ou o identificador que o sistema dá (macOS, iOS,
    /// navegador).
    pub id: String,
    pub name: String,
    /// A força do sinal em dBm (0: o sistema não informou).
    pub rssi: i32,
}

/// Uma característica de um aparelho conectado.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BleCharacteristic {
    pub service: String,
    pub characteristic: String,
    /// `read`, `write`, `write_without_response`, `notify`, `indicate`.
    pub properties: Vec<String>,
}

/// O que o [`BluetoothService`] tem para contar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BluetoothEvent {
    Found(BleDevice),
    /// A procura parou (pedido, erro ou o sistema parou).
    ScanStopped,
    /// Conectado (BLE, com as características; o clássico, sem).
    Connected { device: String, services: Vec<BleCharacteristic> },
    Disconnected(String),
    /// Uma leitura pedida ou um aviso (`notify`/`indicate`).
    Value { device: String, characteristic: String, data: Vec<u8> },
    Written { device: String, characteristic: String },
    /// Bytes que chegaram pelo canal serial (clássico).
    Received { device: String, data: Vec<u8> },
    Error(String),
}

/// Bluetooth (o componente `Bluetooth`): BLE e o canal serial do clássico (SPP/RFCOMM). As
/// operações respondem depois, pelo [`BluetoothService::poll`]; os uuids chegam inteiros e
/// em minúsculas ([`ble_uuid`]).
pub trait BluetoothService {
    fn available(&self) -> bool;
    /// O Bluetooth está ligado.
    fn enabled(&self) -> bool {
        self.available()
    }
    /// Começa (com os serviços que o aparelho anuncia e parte do nome; vazios, todos) ou
    /// para de procurar. A procura que termina por qualquer motivo (parada, erro, permissão
    /// negada) manda [`BluetoothEvent::ScanStopped`], também depois de um `Error`: é ele que
    /// desliga o `scanning` do componente.
    fn scan(&mut self, on: bool, services: Vec<String>, name: String);
    fn connect(&mut self, device: &str);
    fn disconnect(&mut self, device: &str);
    fn read(&mut self, device: &str, service: &str, characteristic: &str);
    fn write(&mut self, device: &str, service: &str, characteristic: &str, data: Vec<u8>, with_response: bool);
    /// Liga ou desliga os avisos de mudança (`notify` ou `indicate`).
    fn subscribe(&mut self, device: &str, service: &str, characteristic: &str, on: bool);
    /// Os aparelhos pareados (clássico): id e nome.
    fn paired(&mut self) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Abre o canal serial (SPP) com um pareado; conecta depois ([`BluetoothEvent::Connected`]).
    fn open_serial(&mut self, device: &str) -> Result<(), String> {
        let _ = device;
        Err(crate::messages::t("o Bluetooth clássico não está disponível aqui"))
    }
    fn send_serial(&mut self, device: &str, data: Vec<u8>) -> Result<(), String> {
        let _ = (device, data);
        Err(crate::messages::t("o Bluetooth clássico não está disponível aqui"))
    }
    fn close_serial(&mut self, device: &str) {
        let _ = device;
    }
    /// O que aconteceu desde a última consulta.
    fn poll(&mut self) -> Vec<BluetoothEvent>;
}

/// O uuid inteiro e em minúsculas: a forma curta do Bluetooth SIG (`180D`, `0x2A37`) vira
/// `0000180d-0000-1000-8000-00805f9b34fb`.
pub fn ble_uuid(text: &str) -> String {
    let t = text.trim().trim_start_matches("0x").trim_start_matches("0X").to_ascii_lowercase();
    if (t.len() == 4 || t.len() == 8) && t.chars().all(|c| c.is_ascii_hexdigit()) {
        format!("{t:0>8}-0000-1000-8000-00805f9b34fb")
    } else {
        t
    }
}

/// Uma notificação push que chegou.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PushMessage {
    /// O id que o serviço deu (vazio se ele não deu).
    pub id: String,
    /// O título e o texto da parte "notification" (vazios numa mensagem só de dados).
    pub title: String,
    pub body: String,
    /// Os dados do app, como um objeto JSON (`{}` sem dados).
    pub data: String,
}

/// O que chega das notificações push.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PushEvent {
    /// O endereço deste aparelho no serviço (o token do FCM, o do APNs em hexadecimal, a
    /// assinatura do Web Push em JSON, o canal do WNS, o endpoint do UnifiedPush): o app
    /// manda ao servidor dele, que usa para enviar.
    Token(String),
    /// Uma mensagem chegou com o app aberto.
    Message(PushMessage),
    /// O usuário tocou na notificação (o app abriu ou voltou para a frente por ela).
    Opened(PushMessage),
    Error(String),
}

/// A configuração do registro. Cada serviço usa a parte dele: o FCM (Android), as quatro
/// primeiras, que estão no `google-services.json`; o Web Push, a chave VAPID pública.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PushConfig {
    /// O número do projeto do Firebase (`project_number`, o "sender id").
    pub sender_id: String,
    /// O id do projeto (`project_id`).
    pub project_id: String,
    /// O id do app no Firebase (`mobilesdk_app_id`: `1:123:android:abc`).
    pub app_id: String,
    /// A chave da API (`current_key`).
    pub api_key: String,
    /// A chave VAPID pública (base64url) do servidor que envia o Web Push.
    pub vapid_key: String,
    /// Com o app aberto, a mensagem com título também aparece como notificação do sistema
    /// (sem isso, só o `on_message`).
    pub show_in_foreground: bool,
}

/// Notificações push (o componente `PushNotifications`). O registro responde depois: o
/// token, as mensagens e os toques chegam por [`push_event`] (de qualquer thread, quando o
/// sistema chama) ou pelo [`PushService::poll`].
pub trait PushService {
    /// Há um serviço de push aqui (no Android, o Google Play Services; no navegador, a Push
    /// API e o service worker).
    fn available(&self) -> bool;
    /// O serviço: `fcm`, `apns`, `webpush`, `wns` ou `unifiedpush` (o servidor precisa saber
    /// por onde enviar).
    fn provider(&self) -> &'static str;
    /// Pede a permissão de notificar (onde é preciso) e registra; o token chega como
    /// [`PushEvent::Token`].
    fn register(&mut self, config: &PushConfig);
    /// Deixa de receber (o token deixa de valer).
    fn unregister(&mut self) {}
    /// A própria plataforma mostra a notificação da mensagem (Android, iOS, macOS,
    /// navegador). Sem isso (o WNS raw, o UnifiedPush), o componente mostra pelo
    /// [`NotificationService`] com o `show_in_foreground`.
    fn shows_notifications(&self) -> bool {
        true
    }
    /// O que aconteceu desde a última consulta (as plataformas que guardam numa fila).
    fn poll(&mut self) -> Vec<PushEvent> {
        Vec::new()
    }
}

/// O que toca agora, para os controles de mídia do sistema (o quadro do volume do Windows, o
/// painel do Linux, a Central de Controle, a tela bloqueada).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Em segundos (0: não se sabe).
    pub duration: f64,
    /// Em segundos.
    pub position: f64,
    pub playing: bool,
    /// A capa (PNG ou JPEG, como está no arquivo).
    pub cover: Option<Vec<u8>>,
    /// Há faixa seguinte e anterior (os botões do sistema ficam ligados).
    pub can_next: bool,
    pub can_previous: bool,
}

/// O que o sistema pede ao app (as teclas de mídia, os botões do painel e do fone).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MediaCommand {
    Play,
    Pause,
    /// Tocar ou pausar (a tecla única dos teclados).
    Toggle,
    Stop,
    Next,
    Previous,
    /// Ir para a posição, em segundos.
    Seek(f64),
}

impl MediaCommand {
    /// O nome do comando (`play`, `pause`, `toggle`, `stop`, `next`, `previous`, `seek`).
    pub fn name(self) -> &'static str {
        match self {
            MediaCommand::Play => "play",
            MediaCommand::Pause => "pause",
            MediaCommand::Toggle => "toggle",
            MediaCommand::Stop => "stop",
            MediaCommand::Next => "next",
            MediaCommand::Previous => "previous",
            MediaCommand::Seek(_) => "seek",
        }
    }
}

/// Quem recebe os comandos do sistema (de qualquer thread: o componente repassa à tela).
pub type MediaCommandSink = std::sync::Arc<dyn Fn(MediaCommand) + Send + Sync>;

/// Os controles de mídia do sistema (o componente `MediaSession`; decidido em 21/11). Onde
/// não existe, o serviço fica vazio e o componente não liga.
pub trait MediaSessionService {
    /// Começa a sessão do app: `owner` é o form (o Windows liga a sessão a uma janela), e os
    /// comandos do sistema chegam por `commands`. Erro: não deu para começar aqui.
    fn start(&mut self, owner: Option<crate::ComponentId>, commands: MediaCommandSink) -> Result<(), String>;
    /// O que toca agora (o título, a capa, tocando ou pausado).
    fn update(&mut self, now: &NowPlaying);
    /// Termina a sessão (o app sai dos controles do sistema).
    fn stop(&mut self);
}

static PUSH_EVENTS: std::sync::Mutex<Vec<PushEvent>> = std::sync::Mutex::new(Vec::new());

/// A plataforma entrega um evento de push (de qualquer thread). Fica guardado até o
/// `PushNotifications` pegar: o toque que abriu o app chega antes de o form existir.
pub fn push_event(event: PushEvent) {
    if let Ok(mut list) = PUSH_EVENTS.lock() {
        list.push(event);
    }
}

/// Tira da fila os eventos de push (o `PushNotifications` chama).
pub fn take_push_events() -> Vec<PushEvent> {
    PUSH_EVENTS.lock().map(|mut list| std::mem::take(&mut *list)).unwrap_or_default()
}

/// Uma linha de evento de push no formato que as plataformas com código fora do Rust usam
/// (o Java do Android, o service worker): campos separados por tab, `token	<token>`,
/// `message	<id>	<título>	<texto>	<dados JSON>`, `opened	...` e `error	<mensagem>`.
pub fn parse_push_line(line: &str) -> Option<PushEvent> {
    let mut f = line.split('\t');
    let kind = f.next()?;
    let mut next = || f.next().unwrap_or_default().to_string();
    match kind {
        "token" => Some(PushEvent::Token(next())),
        "error" => Some(PushEvent::Error(next())),
        "message" | "opened" => {
            let mut m = PushMessage { id: next(), title: next(), body: next(), data: next() };
            if m.data.trim().is_empty() {
                m.data = "{}".into();
            }
            Some(if kind == "message" { PushEvent::Message(m) } else { PushEvent::Opened(m) })
        }
        _ => None,
    }
}

/// O valor de `key` num objeto JSON de um nível (os dados do push são texto → texto): o
/// texto sem as aspas, ou o valor como está (número, `true`, objeto).
pub fn json_field(json: &str, key: &str) -> Option<String> {
    let chars: Vec<char> = json.chars().collect();
    let mut i = 0;
    let skip_ws = |i: &mut usize| {
        while *i < chars.len() && chars[*i].is_whitespace() {
            *i += 1;
        }
    };
    // Lê um texto entre aspas a partir de `i` (em cima da aspa).
    let read_string = |i: &mut usize| -> Option<String> {
        if chars.get(*i) != Some(&'"') {
            return None;
        }
        *i += 1;
        let mut out = String::new();
        while *i < chars.len() {
            let c = chars[*i];
            *i += 1;
            match c {
                '"' => return Some(out),
                '\\' => {
                    let e = *chars.get(*i)?;
                    *i += 1;
                    match e {
                        'n' => out.push('\n'),
                        't' => out.push('\t'),
                        'r' => out.push('\r'),
                        'b' => out.push('\u{8}'),
                        'f' => out.push('\u{c}'),
                        'u' => {
                            let hex: String = chars.get(*i..*i + 4)?.iter().collect();
                            *i += 4;
                            let mut code = u32::from_str_radix(&hex, 16).ok()?;
                            // Par substituto (emoji): 😀.
                            if (0xD800..0xDC00).contains(&code) && chars.get(*i) == Some(&'\\') && chars.get(*i + 1) == Some(&'u') {
                                let low: String = chars.get(*i + 2..*i + 6)?.iter().collect();
                                if let Ok(low) = u32::from_str_radix(&low, 16) {
                                    *i += 6;
                                    code = 0x10000 + ((code - 0xD800) << 10) + (low.wrapping_sub(0xDC00) & 0x3FF);
                                }
                            }
                            out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                        }
                        other => out.push(other),
                    }
                }
                c => out.push(c),
            }
        }
        None
    };
    skip_ws(&mut i);
    if chars.get(i) != Some(&'{') {
        return None;
    }
    i += 1;
    loop {
        skip_ws(&mut i);
        if chars.get(i) == Some(&'}') || i >= chars.len() {
            return None;
        }
        let name = read_string(&mut i)?;
        skip_ws(&mut i);
        if chars.get(i) != Some(&':') {
            return None;
        }
        i += 1;
        skip_ws(&mut i);
        let value = if chars.get(i) == Some(&'"') {
            read_string(&mut i)?
        } else {
            // Número, literal, objeto ou lista: até a vírgula ou o fecha do mesmo nível.
            let start = i;
            let (mut depth, mut quoted) = (0i32, false);
            while i < chars.len() {
                let c = chars[i];
                if quoted {
                    if c == '\\' {
                        i += 1;
                    } else if c == '"' {
                        quoted = false;
                    }
                } else {
                    match c {
                        '"' => quoted = true,
                        '{' | '[' => depth += 1,
                        '}' | ']' if depth == 0 => break,
                        '}' | ']' => depth -= 1,
                        ',' if depth == 0 => break,
                        _ => {}
                    }
                }
                i += 1;
            }
            chars[start..i.min(chars.len())].iter().collect::<String>().trim().to_string()
        };
        if name == key {
            return Some(value);
        }
        skip_ws(&mut i);
        if chars.get(i) == Some(&',') {
            i += 1;
        }
    }
}

/// A mensagem de um push que chega cru (o WNS do tipo raw, o UnifiedPush, o Web Push): um
/// objeto JSON com `title`, `body`, `id` e `data` (objeto), ou no formato do FCM
/// (`{"notification": {"title", "body"}, "data": {...}}`). O que não for JSON vira o texto.
pub fn push_message_from_payload(text: &str) -> PushMessage {
    let text = text.trim();
    if !text.starts_with('{') {
        return PushMessage { body: text.to_string(), data: "{}".into(), ..Default::default() };
    }
    let notification = json_field(text, "notification").unwrap_or_default();
    let pick = |key: &str| json_field(text, key).or_else(|| json_field(&notification, key)).unwrap_or_default();
    let data = json_field(text, "data").filter(|d| d.trim_start().starts_with('{')).unwrap_or_else(|| "{}".into());
    PushMessage { id: pick("id"), title: pick("title"), body: pick("body"), data }
}

/// Um texto de modelo com os dados de uma mensagem: `{chave}` vira o valor da chave no
/// objeto JSON `data` (vazio se não houver); `{{` e `}}` são as chaves literais.
pub fn render_template(template: &str, data: &str) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            out.push_str(&tail[..1]);
            rest = &tail[2..];
        } else if let (true, Some(end)) = (tail.starts_with('{'), tail.find('}')) {
            out.push_str(&json_field(data, tail[1..end].trim()).unwrap_or_default());
            rest = &tail[end + 1..];
        } else {
            out.push_str(&tail[..1]);
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Um filtro de dados (`kind=call;priority=high`): todas as condições valem (`chave=valor`,
/// `chave!=valor`, `chave` sozinha: existe e não é vazia). Vazio: aceita tudo.
pub fn data_matches(filter: &str, data: &str) -> bool {
    filter.split(';').map(str::trim).filter(|c| !c.is_empty()).all(|c| {
        if let Some((k, v)) = c.split_once("!=") {
            json_field(data, k.trim()).unwrap_or_default() != v.trim()
        } else if let Some((k, v)) = c.split_once('=') {
            json_field(data, k.trim()).unwrap_or_default() == v.trim()
        } else {
            json_field(data, c).is_some_and(|v| !v.is_empty())
        }
    })
}

/// O texto em JSON (com as aspas), para as plataformas que montam JSON à mão.
pub fn json_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// O que volta de uma ação executada pela plataforma.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionEvent {
    /// `open` (o app abriu pela ação), `button` (um botão da notificação), `click` (o corpo
    /// da notificação), `timeout` (passou o tempo sem resposta) ou `trigger` (uma regra do
    /// push disparou).
    pub kind: String,
    /// O caminho do componente (`frmPrincipal.wake1`; o `PushTrigger` no `trigger`).
    pub component: String,
    /// O id do botão (no `button`).
    pub detail: String,
    /// Os dados da mensagem (JSON).
    pub data: String,
}

/// Uma linha de evento de ação (`tipo	componente	detalhe	dados`), como o Java manda.
pub fn parse_action_line(line: &str) -> Option<ActionEvent> {
    let mut f = line.split('\t');
    let kind = f.next().filter(|k| !k.is_empty())?.to_string();
    let component = f.next()?.to_string();
    let detail = f.next().unwrap_or_default().to_string();
    let data = f.next().filter(|d| !d.trim().is_empty()).unwrap_or("{}").to_string();
    Some(ActionEvent { kind, component, detail, data })
}

/// As ações do aparelho executadas pela própria plataforma (o Android, com o app fechado e a
/// tela bloqueada). A ação vai como JSON (o `spec` que o componente monta: `type` `wake` ou
/// `notify`, os textos de modelo, os botões...); os dados, como o objeto JSON da mensagem.
pub trait ActionService {
    fn execute(&mut self, spec: &str, data: &str) -> Result<(), String>;
    /// Para a ação do componente (o toque, a notificação, o app por cima do bloqueio).
    fn stop(&mut self, component: &str);
    /// Grava as regras do `PushTrigger` (uma lista JSON) para valerem com o app fechado: a
    /// mensagem que casa executa a ação ali mesmo, antes de o app abrir.
    fn set_push_rules(&mut self, rules: &str);
    /// O que aconteceu desde a última consulta (também o que aconteceu com o app fechado).
    fn poll(&mut self) -> Vec<ActionEvent>;
}

/// O som de um toque que repete até a resposta ([`RingtoneService`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RingtoneKind {
    /// O toque de chamada.
    #[default]
    Call,
    /// O som de notificação.
    Notification,
    /// O som de alarme.
    Alarm,
}

/// Toca um toque em repetição até alguém parar: o `WakeAppAction` no desktop, onde não há o
/// [`ActionService`] que toca pelo sistema. O `aylis-media` põe o dele ao registrar as
/// classes (o som do sistema, ou um toque sintetizado quando o sistema não tem o arquivo);
/// sem ele, a ação avisa sem tocar. `owner` é o caminho do componente que toca: cada um para
/// só o seu.
pub trait RingtoneService {
    /// Começa a tocar `kind` em repetição (o toque anterior do mesmo `owner` para).
    fn start(&mut self, owner: &str, kind: RingtoneKind) -> Result<(), String>;
    /// Para o toque de `owner` (sem toque, nada).
    fn stop(&mut self, owner: &str);
    /// O toque de `owner` está tocando.
    fn is_playing(&self, owner: &str) -> bool;
}

/// Um valor da automação OLE (o `VARIANT` do Windows, no que interessa a um app).
#[derive(Clone, Debug, PartialEq)]
pub enum OleValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    /// Data e hora como o OLE guarda: dias desde 30/12/1899, a fração é a hora
    /// ([`ole_date`], [`ole_date_parts`]).
    Date(f64),
    /// Um objeto do programa (`Workbook`, `Range`): o número que o serviço deu, até o
    /// [`OleService::release`].
    Object(u64),
    /// Uma matriz (linhas × colunas), como o `Range.Value` de várias células: vai e volta
    /// numa chamada só.
    Array(Vec<Vec<OleValue>>),
}

/// Automação OLE (o `IDispatch`): o app comanda um programa instalado (Excel, Word,
/// Outlook...) pelos nomes do próprio programa. Cada chamada atravessa processos e custa
/// milissegundos: os componentes mandam matrizes inteiras, nunca uma célula por vez.
///
/// Só cria o que [`ole_allowed`] permite: um programa qualquer (`WScript.Shell`)
/// executaria comandos.
pub trait OleService {
    /// Cria o objeto do programa pelo ProgID (`Excel.Application`); com `running`, pega o
    /// que já está aberto e só cria se não houver.
    fn create(&mut self, prog_id: &str, running: bool) -> Result<u64, String>;
    /// Lê a propriedade ou chama o método `name` do objeto (como o VBA, os dois de uma vez).
    fn invoke(&mut self, object: u64, name: &str, args: Vec<OleValue>) -> Result<OleValue, String>;
    /// Grava a propriedade `name` (com os argumentos dela, como `Cells(1, 2)`).
    fn put(&mut self, object: u64, name: &str, args: Vec<OleValue>, value: OleValue) -> Result<(), String>;
    /// Larga o objeto (o programa fecha quando ninguém mais o segura).
    fn release(&mut self, object: u64);
    /// Quanto esperar o programa em cada chamada (um diálogo aberto nele o prende).
    fn set_timeout(&mut self, seconds: f64) {
        let _ = seconds;
    }
    /// Quem larga um objeto sem o `Ui` à mão (o componente liberado, no `Drop`).
    fn releaser(&self) -> Option<OleReleaser> {
        None
    }
}

/// Larga um objeto da automação de qualquer lugar ([`OleService::releaser`]).
pub type OleReleaser = std::sync::Arc<dyn Fn(u64) + Send + Sync>;

/// Os programas que a automação pode criar. Os do Office vêm permitidos; outro programa entra
/// pelo código do app ([`allow_ole`]), nunca por propriedade ou protocolo: quem manda
/// na tela de fora (um backend remoto) não escolhe o que roda nesta máquina.
static OLE_ALLOWED: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

/// Os ProgIDs permitidos sem pedir.
pub const OLE_DEFAULT: &[&str] = &["Excel.Application", "Word.Application", "Outlook.Application", "PowerPoint.Application"];

/// Permite criar `prog_id` (`AutoCAD.Application`, `SldWorks.Application`).
pub fn allow_ole(prog_id: &str) {
    if let Ok(mut list) = OLE_ALLOWED.write() {
        if !list.iter().any(|p| p.eq_ignore_ascii_case(prog_id)) {
            list.push(prog_id.to_string());
        }
    }
}

/// Se `prog_id` pode ser criado (sem diferenciar maiúsculas; a versão no fim, como
/// `Excel.Application.16`, conta como o mesmo programa).
pub fn ole_allowed(prog_id: &str) -> bool {
    let id = prog_id.trim();
    let base = match id.rsplit_once('.') {
        Some((head, tail)) if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) => head,
        _ => id,
    };
    let ok = |p: &str| p.eq_ignore_ascii_case(base) || p.eq_ignore_ascii_case(id);
    OLE_DEFAULT.iter().any(|p| ok(p)) || OLE_ALLOWED.read().is_ok_and(|l| l.iter().any(|p| ok(p)))
}

/// A data do OLE (dias desde 30/12/1899) de ano, mês, dia, hora, minuto e segundo.
pub fn ole_date(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> f64 {
    // Dias desde 1/1/1970 (o algoritmo de Howard Hinnant), mais os 25.569 até lá.
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468 + 25_569;
    days as f64 + f64::from(hour * 3600 + minute * 60 + second) / 86_400.0
}

/// Ano, mês, dia, hora, minuto e segundo de uma data do OLE.
pub fn ole_date_parts(date: f64) -> (i32, u32, u32, u32, u32, u32) {
    let mut days = date.floor() as i64;
    let mut secs = ((date - date.floor()) * 86_400.0).round() as i64;
    if secs >= 86_400 {
        days += 1;
        secs -= 86_400;
    }
    let z = days - 25_569 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
    (year, month, day, (secs / 3600) as u32, (secs % 3600 / 60) as u32, (secs % 60) as u32)
}

/// Um valor do WMI: uma propriedade de um objeto, já no tipo do CIM.
#[derive(Clone, Debug, PartialEq)]
pub enum WmiValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    /// Data e hora local em ISO (`2026-11-12T08:30:00`), do `CIM_DATETIME` ([`wmi_datetime`]).
    DateTime(String),
    /// Uma lista (`CIM_FLAG_ARRAY`: os IPs de uma placa de rede).
    Array(Vec<WmiValue>),
    /// Um objeto embutido (o `TargetInstance` de um evento): nome e valor de cada propriedade.
    Object(Vec<(String, WmiValue)>),
}

/// O tipo de uma coluna do resultado (o `CIMTYPE` da propriedade).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WmiType {
    #[default]
    String,
    Integer,
    Float,
    Boolean,
    DateTime,
    Array,
    Object,
}

/// Uma coluna do resultado: o nome da propriedade e o tipo dela.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WmiColumn {
    pub name: String,
    pub kind: WmiType,
}

/// O resultado de uma consulta: as colunas (as propriedades, na ordem do `SELECT` quando ele
/// lista os nomes) e um valor por coluna em cada linha.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WmiTable {
    pub columns: Vec<WmiColumn>,
    pub rows: Vec<Vec<WmiValue>>,
}

/// O fim de uma consulta (chamado na thread do WMI; o componente leva à tela pelo
/// [`Poster`](crate::Poster)).
pub type WmiDone = Box<dyn FnOnce(Result<WmiTable, String>) + Send>;

/// Quem recebe os eventos de uma assinatura: as propriedades do evento (com o
/// `TargetInstance` como objeto) ou o erro que a encerrou.
pub type WmiListener = std::sync::Arc<dyn Fn(Result<Vec<(String, WmiValue)>, String>) + Send + Sync>;

/// Uma assinatura de eventos do WMI: para quando é largada.
pub struct WmiWatch(Option<Box<dyn FnOnce() + Send>>);

impl WmiWatch {
    /// `stop` para a assinatura (a plataforma diz como).
    pub fn new(stop: impl FnOnce() + Send + 'static) -> Self {
        Self(Some(Box::new(stop)))
    }
}

impl Drop for WmiWatch {
    fn drop(&mut self) {
        if let Some(stop) = self.0.take() {
            stop();
        }
    }
}

/// O WMI do Windows pela API nativa (`IWbemLocator`/`IWbemServices`; o componente
/// `WmiQuery`). Só consulta (WQL), sempre nesta máquina: nada de métodos (`Win32_Process.Create`
/// executaria programas) nem de outro computador ([`wmi_namespace`]). Tudo em segundo plano:
/// a consulta responde pelo `done`, e os eventos, pelo `listener`.
pub trait WmiService {
    /// Roda a consulta (`SELECT * FROM Win32_LogicalDisk`) no namespace (`root\cimv2`).
    fn query(&mut self, namespace: &str, wql: &str, done: WmiDone);
    /// Assina uma consulta de eventos (`SELECT * FROM __InstanceCreationEvent WITHIN 2 WHERE
    /// TargetInstance ISA 'Win32_Process'`): cada evento chega no `listener` até a assinatura
    /// ser largada.
    fn watch(&mut self, namespace: &str, wql: &str, listener: WmiListener) -> Result<WmiWatch, String>;
}

/// O namespace conferido e normalizado (`root/cimv2` → `root\cimv2`): começa por `root` e só
/// tem letras, números e `_`. Um computador (`\\servidor\root\cimv2`) é recusado: a tela não
/// abre conexão com outra máquina.
pub fn wmi_namespace(namespace: &str) -> Result<String, String> {
    let ns = namespace.trim().replace('/', "\\");
    let ns = if ns.is_empty() { "root\\cimv2".to_string() } else { ns };
    let valid = ns.split('\\').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '_'));
    if !valid || !ns.split('\\').next().is_some_and(|r| r.eq_ignore_ascii_case("root")) {
        return Err(crate::messages::tf("namespace do WMI inválido '{0}' (só desta máquina, como root\\cimv2)", &[&namespace]));
    }
    Ok(ns)
}

/// A data do CIM (`20261112083000.000000-180`: hora local e o fuso em minutos) em ISO
/// (`2026-11-12T08:30:00`). Um intervalo (`00000001132312.000000:000`) ou um texto que não
/// é data dá `None`.
pub fn wmi_datetime(text: &str) -> Option<String> {
    let t = text.trim();
    let b = t.as_bytes();
    if b.len() < 14 || !b[..14].iter().all(u8::is_ascii_digit) || b.get(21) == Some(&b':') {
        return None;
    }
    let (y, mo, d, h, mi, s) = (&t[0..4], &t[4..6], &t[6..8], &t[8..10], &t[10..12], &t[12..14]);
    let month: u32 = mo.parse().ok()?;
    let day: u32 = d.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(format!("{y}-{mo}-{d}T{h}:{mi}:{s}"))
}

/// Os nomes das propriedades de um `SELECT a, b FROM ...`, na ordem (vazio com `*`): o
/// resultado do WMI vem em ordem alfabética, e as colunas seguem o que a consulta pediu.
pub fn wmi_select_list(wql: &str) -> Vec<String> {
    let t = wql.trim();
    let lower = t.to_ascii_lowercase();
    let (Some(rest), Some(from)) = (lower.strip_prefix("select"), lower.find(" from ")) else { return Vec::new() };
    let start = t.len() - rest.len();
    if from < start {
        return Vec::new();
    }
    t[start..from].split(',').map(str::trim).filter(|n| !n.is_empty() && *n != "*").map(str::to_string).collect()
}


/// Fuso horário: a plataforma liga uma função que devolve, para um instante UTC (segundos
/// desde 1970), quantos segundos o horário local está à frente (com horário de verão). Sem
/// ela (testes, servidor), o horário local é o UTC.
static LOCAL_OFFSET: std::sync::RwLock<Option<fn(i64) -> i64>> = std::sync::RwLock::new(None);

pub fn set_local_offset_fn(f: fn(i64) -> i64) {
    if let Ok(mut slot) = LOCAL_OFFSET.write() {
        *slot = Some(f);
    }
}

/// O fuso fixado pelo projeto (`time_zone` no `.aylisproj`): vale no lugar do fuso do
/// aparelho, para todos verem a hora da empresa.
static PROJECT_OFFSET: std::sync::RwLock<Option<fn(i64) -> i64>> = std::sync::RwLock::new(None);

/// O projeto fixa o fuso (veja [`PROJECT_OFFSET`]); `None` volta ao do aparelho.
pub fn set_project_offset_fn(f: Option<fn(i64) -> i64>) {
    if let Ok(mut slot) = PROJECT_OFFSET.write() {
        *slot = f;
    }
}

/// Segundos que o horário local está à frente do UTC no instante `utc`: o fuso do projeto,
/// se houver, senão o do aparelho.
pub fn local_offset(utc: i64) -> i64 {
    let project = PROJECT_OFFSET.read().ok().and_then(|f| *f);
    project.or_else(|| LOCAL_OFFSET.read().ok().and_then(|f| *f)).map_or(0, |f| f(utc))
}
