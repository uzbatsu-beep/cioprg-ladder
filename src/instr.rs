//! База инструкций Yaskawa YRC1000.
//!
//! Источник — «YRC1000 CONTROLLER (MASTER CABINET) BASIC INFORMATION», глава 12
//! «Standard Ladder Program», раздел 12.2 «Instruction Description». Форматы,
//! типы и диапазоны параметров взяты оттуда; где данных в руководстве нет,
//! это помечено явно.

/// Роль операнда в инструкции.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Операнд читается (источник).
    Read,
    /// Операнд записывается (назначение).
    Write,
    /// Читается и записывается.
    ReadWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Contact,
    Coil,
    Timer,
    Counter,
    Transfer,
    Arithmetic,
    Logic,
    Shift,
    Compare,
    Control,
}

impl Category {
    pub fn ru(self) -> &'static str {
        match self {
            Category::Contact => "контакт",
            Category::Coil => "катушка",
            Category::Timer => "таймер",
            Category::Counter => "счётчик",
            Category::Transfer => "передача данных",
            Category::Arithmetic => "арифметика",
            Category::Logic => "логика над данными",
            Category::Shift => "сдвиг/вращение",
            Category::Compare => "сравнение",
            Category::Control => "управление",
        }
    }
}

/// Один параметр инструкции.
#[derive(Debug, Clone, Copy)]
pub struct Param {
    /// Имя в формате руководства: `S1`, `S2`, `D`, `n`, `#XXXXX`.
    pub name: &'static str,
    pub role: Role,
    /// Допустимые типы и диапазоны — как в руководстве.
    pub types: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct InstrInfo {
    pub op: &'static str,
    pub title: &'static str,
    /// English title (manual wording).
    pub title_en: &'static str,
    pub category: Category,
    /// Формат записи мнемоники: `ADD S1, S2, D`.
    pub format: &'static str,
    pub params: &'static [Param],
    /// Назначение и принцип работы (по руководству).
    pub func: &'static str,
    /// English function description (manual wording).
    pub func_en: &'static str,
    /// Особенности и ограничения.
    pub notes: &'static [&'static str],
    /// Ссылка на руководство.
    pub source: &'static str,
}

const YRC: &str = "YRC1000 Basic Information, гл. 12 «Standard Ladder Program»";

use Category::*;
use Role::*;

const P_BIT: Param = Param {
    name: "#XXXXX",
    role: Read,
    types: "Реле (#XXXXX), 5 цифр",
};

static DB: &[InstrInfo] = &[
    // ---------------------------------------------------------- контакты
    InstrInfo {
        op: "STR",
        title: "Store — начало цепи, НО контакт",
        title_en: "Store — NO contact",
        category: Contact,
        format: "STR #XXXXX",
        params: &[P_BIT],
        func: "Заносит текущий результат в стек и начинает новую цепь с контакта «нормально открыт»: \
               условие истинно, когда сигнал включён.",
        func_en: "Pushes the current result onto the stack and starts a normally open contact: true while the signal is ON.",
        notes: &["С этого оператора начинается Line (сеть) или параллельная ветка."],
        source: YRC,
    },
    InstrInfo {
        op: "STR-NOT",
        title: "Store Not — НЗ контакт",
        title_en: "Store Not — NC contact",
        category: Contact,
        format: "STR-NOT #XXXXX",
        params: &[P_BIT],
        func: "То же, что STR, но контакт «нормально закрыт»: условие истинно, когда сигнал выключен.",
        func_en: "Same as STR but normally closed: true while the signal is OFF.",
        notes: &[],
        source: YRC,
    },
    InstrInfo {
        op: "AND",
        title: "AND — последовательное включение",
        title_en: "AND — series contact",
        category: Contact,
        format: "AND #XXXXX",
        params: &[P_BIT],
        func: "Добавляет НО контакт последовательно к текущему условию.",
        func_en: "Adds a normally open contact in series with the current condition.",
        notes: &[],
        source: YRC,
    },
    InstrInfo {
        op: "AND-NOT",
        title: "AND Not — последовательное НЗ",
        title_en: "AND Not — series NC",
        category: Contact,
        format: "AND-NOT #XXXXX",
        params: &[P_BIT],
        func: "Добавляет НЗ контакт последовательно к текущему условию.",
        func_en: "Adds a normally closed contact in series with the current condition.",
        notes: &[],
        source: YRC,
    },
    InstrInfo {
        op: "OR",
        title: "OR — параллельное включение",
        title_en: "OR — parallel contact",
        category: Contact,
        format: "OR #XXXXX",
        params: &[P_BIT],
        func: "Добавляет НО контакт параллельно текущему условию.",
        func_en: "Adds a normally open contact in parallel with the current condition.",
        notes: &[],
        source: YRC,
    },
    InstrInfo {
        op: "OR-NOT",
        title: "OR Not — параллельное НЗ",
        title_en: "OR Not — parallel NC",
        category: Contact,
        format: "OR-NOT #XXXXX",
        params: &[P_BIT],
        func: "Добавляет НЗ контакт параллельно текущему условию.",
        func_en: "Adds a normally closed contact in parallel with the current condition.",
        notes: &[],
        source: YRC,
    },
    InstrInfo {
        op: "AND-STR",
        title: "AND Store — соединение блоков последовательно",
        title_en: "AND Store — join blocks",
        category: Contact,
        format: "AND-STR",
        params: &[],
        func: "Соединяет последовательно блок, отложенный в стеке, с текущим блоком \
               (аналог ANB). Закрывает параллельную группу перед последовательным продолжением.",
        func_en: "Joins the block held on the stack with the current block in series (ANB).",
        notes: &[],
        source: YRC,
    },
    InstrInfo {
        op: "OR-STR",
        title: "OR Store — соединение блоков параллельно",
        title_en: "OR Store — join blocks",
        category: Contact,
        format: "OR-STR",
        params: &[],
        func: "Соединяет параллельно блок, отложенный в стеке, с текущим блоком (аналог ORB).",
        func_en: "Joins the block held on the stack with the current block in parallel (ORB).",
        notes: &[],
        source: YRC,
    },
    // ---------------------------------------------------------- катушки
    InstrInfo {
        op: "OUT",
        title: "OUT — катушка",
        title_en: "OUT — coil",
        category: Coil,
        format: "OUT #XXXXX",
        params: &[Param {
            name: "#XXXXX",
            role: Write,
            types: "Реле (#XXXXX)",
        }],
        func: "Записывает результат условия цепи в реле: при истинном условии сигнал включается, \
               при ложном — выключается.",
        func_en: "Writes the rung result to a relay: ON when the condition is true, OFF otherwise.",
        notes: &["Два и более OUT на одно и то же реле не допускаются."],
        source: YRC,
    },
    InstrInfo {
        op: "OUT-NOT",
        title: "OUT Not — инверсная катушка",
        title_en: "OUT Not — inverted coil",
        category: Coil,
        format: "OUT-NOT #XXXXX",
        params: &[Param {
            name: "#XXXXX",
            role: Write,
            types: "Реле (#XXXXX)",
        }],
        func: "Записывает в реле инверсию условия цепи.",
        func_en: "Writes the inverted rung result to a relay.",
        notes: &[],
        source: YRC,
    },
    // ---------------------------------------------------------- таймеры
    InstrInfo {
        op: "TMR",
        title: "TMR — таймер с задержкой включения",
        title_en: "TMR — on-delay timer",
        category: Timer,
        format: "TMR D, S",
        params: &[
            Param {
                name: "D (Curr Value)",
                role: Write,
                types: "Регистр M000-M559",
            },
            Param {
                name: "S (Set Value)",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535",
            },
        ],
        func: "Таймер с задержкой включения, работает по двоичному значению. Внутренний такт — 0,1 с. \
               Пока вход не включён, счёт не идёт и Curr Value = Set Value, контакт TMR выключен. \
               При включении входа Curr Value уменьшается на 1 каждые 0,1 с; когда достигает 0, \
               контакт TMR включается и остаётся включённым, пока вход включён.",
        func_en: "On-delay timer working on a binary value; internal clock 0.1 s. Counting starts when the input turns ON, the current value decreases every 0.1 s and the TMR contact turns ON at zero.",
        notes: &[
            "Значение времени задаётся в единицах 0,1 с: S=100 — примерно 10 с.",
            "Следующий OUT управляется контактом завершения TMR, а не входом запуска." ,
            "Регистр текущего значения нельзя использовать как результат других инструкций.",
        ],
        source: "YRC1000 Basic Information, 12.2.12",
    },
    InstrInfo {
        op: "CNT",
        title: "CNT — вычитающий счётчик",
        title_en: "CNT — down counter",
        category: Counter,
        format: "CNT D, S",
        params: &[
            Param {
                name: "D (Curr Value)",
                role: Write,
                types: "Регистр M000-M559",
            },
            Param {
                name: "S (Set Value)",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535",
            },
        ],
        func: "Вычитающий счётчик. Пока вход сброса включён, счёт не идёт, Curr Value = Set Value, \
               контакт CNT выключен. Каждый переход входа счёта из OFF в ON уменьшает Curr Value на 1; \
               при достижении 0 контакт CNT включается и держится, пока сброс выключен. \
               При включении питания YRC1000 счётчик сбрасывается.",
        func_en: "Down counter; counts OFF-to-ON transitions of the counter input, current value decreases to zero and the CNT contact turns ON. Reset holds the value at the preset.",
        notes: &["Счёт — по фронту OFF→ON входа счёта.","Первое условие — C (счёт), второе — R (сброс); R имеет приоритет. Следующий OUT управляется контактом CNT, а не условием C или R напрямую."],
        source: "YRC1000 Basic Information, 12.2.13",
    },
    // ---------------------------------------------------------- групповая передача
    InstrInfo {
        op: "GSTR",
        title: "GSTR — групповая передача (чтение)",
        title_en: "GSTR — group transfer (read)",
        category: Transfer,
        format: "GSTR #XXXXX",
        params: &[Param {
            name: "#XXXXX",
            role: Read,
            types: "Реле (#XXXXX)",
        }],
        func: "Парная инструкция с GOUT: GSTR читает группу сигналов, GOUT записывает её в другую \
               группу. В руководстве они всегда применяются парой и отображаются как GRP.",
        func_en: "Paired with GOUT: reads a group of signals that GOUT writes to another group; shown as GRP.",
        notes: &["Два и более GOUT на одно и то же реле не допускаются."],
        source: "YRC1000 Basic Information, 12.2.14",
    },
    InstrInfo {
        op: "GOUT",
        title: "GOUT — групповая передача (запись)",
        title_en: "GOUT — group transfer (write)",
        category: Transfer,
        format: "GOUT #XXXXX",
        params: &[Param {
            name: "#XXXXX",
            role: Write,
            types: "Реле (#XXXXX)",
        }],
        func: "Парная инструкция к GSTR: записывает прочитанную группу сигналов в указанную группу.",
        func_en: "Paired with GSTR: writes the group read by GSTR into the target group.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.14",
    },
    // ---------------------------------------------------------- импульсы
    InstrInfo {
        op: "GRP",
        title: "GRP — групповая передача 8 бит",
        title_en: "GRP — group transfer (8 bits)",
        category: Transfer,
        format: "GSTR #XXXXX0 / GOUT #XXXXX0",
        params: &[
            Param {
                name: "GSTR #XXXXX0",
                role: Read,
                types: "Начало группы из 8 бит (адрес кратен 8, заканчивается на 0)",
            },
            Param {
                name: "GOUT #XXXXX0",
                role: Write,
                types: "Начало группы-приёмника из 8 бит",
            },
        ],
        func: "GSTR и GOUT — это один блок: содержимое одной группы (8 бит), начиная с адреса \
               источника, пересылается в группу с адреса приёмника. В Ladder Editor блок \
               показывается как GRP с адресом источника сверху и адресом приёмника снизу.",
        func_en: "GSTR and GOUT form a single GRP block: 8 bits starting at the source address are \
                  copied to the group at the destination address.",
        notes: &[
            "GSTR и GOUT всегда применяются парой и считаются одним блоком.",
            "Адреса задают начало группы из 8 бит.",
        ],
        source: "YRC1000 Basic Information, 12.2.14",
    },
    InstrInfo {
        op: "PLS",
        title: "PLS — импульс по фронту",
        title_en: "PLS — rising-edge pulse",
        category: Coil,
        format: "PLS #XXXXX",
        params: &[Param {
            name: "#XXXXX",
            role: Write,
            types: "Реле (#XXXXX)",
        }],
        func: "Выдаёт импульс длительностью один скан при переходе входного условия из OFF в ON.",
        func_en: "Outputs a one-scan pulse when the input condition goes from OFF to ON.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.15",
    },
    InstrInfo {
        op: "PLF",
        title: "PLF — импульс по спаду",
        title_en: "PLF — falling-edge pulse",
        category: Coil,
        format: "PLF #XXXXX",
        params: &[Param {
            name: "#XXXXX",
            role: Write,
            types: "Реле (#XXXXX)",
        }],
        func: "Выдаёт импульс длительностью один скан при переходе входного условия из ON в OFF.",
        func_en: "Outputs a one-scan pulse when the input condition goes from ON to OFF.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.16",
    },
    // ---------------------------------------------------------- арифметика
    InstrInfo {
        op: "ADD",
        title: "ADD — сложение",
        title_en: "ADD — addition",
        category: Arithmetic,
        format: "ADD S1, S2, D",
        params: &[
            Param {
                name: "S1",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535",
            },
            Param {
                name: "S2",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599",
            },
        ],
        func: "Складывает S1 и S2 (16-бит без знака) и записывает результат в D при включённом входе. \
               Меняет флаги: переноса #51400 и нуля #51401; флаг ошибки #51402 не используется.",
        func_en: "Adds S1 and S2 (16-bit unsigned) and stores the result in D; carry #51400 and zero #51401 flags change.",
        notes: &["Результат больше 65535 даёт перенос и остаток S1+S2-65536."],
        source: "YRC1000 Basic Information, 12.2.17",
    },
    InstrInfo {
        op: "SUB",
        title: "SUB — вычитание",
        title_en: "SUB — subtraction",
        category: Arithmetic,
        format: "SUB S1, S2, D",
        params: &[
            Param {
                name: "S1",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535",
            },
            Param {
                name: "S2",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599",
            },
        ],
        func: "Вычитает S2 из S1 и записывает разность в D при включённом входе; меняет флаги.",
        func_en: "Subtracts S2 from S1 and stores the difference in D; arithmetic flags change.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.18",
    },
    InstrInfo {
        op: "MUL",
        title: "MUL — умножение",
        title_en: "MUL — multiplication",
        category: Arithmetic,
        format: "MUL S1, S2, D",
        params: &[
            Param {
                name: "S1",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535",
            },
            Param {
                name: "S2",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599",
            },
        ],
        func: "Умножает S1 на S2 и записывает произведение в D при включённом входе; меняет флаги.",
        func_en: "Multiplies S1 by S2 and stores the product in D; arithmetic flags change.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.19",
    },
    InstrInfo {
        op: "DIV",
        title: "DIV — деление",
        title_en: "DIV — division",
        category: Arithmetic,
        format: "DIV S1, S2, D",
        params: &[
            Param {
                name: "S1",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535",
            },
            Param {
                name: "S2",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599",
            },
        ],
        func: "Делит S1 на S2 и записывает частное в D при включённом входе; меняет флаги.",
        func_en: "Divides S1 by S2 and stores the quotient in D; division by zero raises the error flag.",
        notes: &["Деление на 0 — ошибка, флаг #51402."],
        source: "YRC1000 Basic Information, 12.2.20",
    },
    InstrInfo {
        op: "MOD",
        title: "MOD — остаток от деления",
        title_en: "MOD — remainder",
        category: Arithmetic,
        format: "MOD S1, S2, D",
        params: &[
            Param {
                name: "S1",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535",
            },
            Param {
                name: "S2",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599",
            },
        ],
        func: "Записывает в D остаток от деления S1 на S2 при включённом входе.",
        func_en: "Stores the remainder of S1 divided by S2 in D.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.21",
    },
    // ---------------------------------------------------------- преобразование
    InstrInfo {
        op: "BIN",
        title: "BIN — BCD в двоичное",
        title_en: "BIN — BCD to binary",
        category: Transfer,
        format: "BIN S, D",
        params: &[
            Param {
                name: "S",
                role: Read,
                types: "Регистр M000-M999, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
        ],
        func: "Преобразует BCD-значение S в двоичное и записывает в D при включённом входе.",
        func_en: "Converts a BCD value from S to binary and stores it in D.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.22",
    },
    InstrInfo {
        op: "BCD",
        title: "BCD — двоичное в BCD",
        title_en: "BCD — binary to BCD",
        category: Transfer,
        format: "BCD S, D",
        params: &[
            Param {
                name: "S",
                role: Read,
                types: "Регистр M000-M999, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
        ],
        func: "Преобразует двоичное значение S в BCD и записывает в D при включённом входе.",
        func_en: "Converts a binary value from S to BCD and stores it in D.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.23",
    },
    InstrInfo {
        op: "MOV",
        title: "MOV — пересылка",
        title_en: "MOV — move",
        category: Transfer,
        format: "MOV S, D",
        params: &[
            Param {
                name: "S",
                role: Read,
                types: "Регистр M000-M999, десятичное, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
        ],
        func: "Пересылает S в D при включённом входе. Меняет флаг переноса #51400.",
        func_en: "Copies S to D while the input is ON; the carry flag changes.",
        notes: &["Один и тот же регистр нельзя использовать как результат нескольких инструкций."],
        source: "YRC1000 Basic Information, 12.2.24",
    },
    // ---------------------------------------------------------- логика над данными
    InstrInfo {
        op: "WAND",
        title: "WAND — побитовое И",
        title_en: "WAND — bitwise AND",
        category: Logic,
        format: "WAND S1, S2, D",
        params: &[
            Param {
                name: "S1",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "S2",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599, реле (байт) #XXXX0",
            },
        ],
        func: "Побитовое И над S1 и S2, результат в D при включённом входе.",
        func_en: "Bitwise AND of S1 and S2, result in D.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.25",
    },
    InstrInfo {
        op: "WOR",
        title: "WOR — побитовое ИЛИ",
        title_en: "WOR — bitwise OR",
        category: Logic,
        format: "WOR S1, S2, D",
        params: &[
            Param {
                name: "S1",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "S2",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599, реле (байт) #XXXX0",
            },
        ],
        func: "Побитовое ИЛИ над S1 и S2, результат в D при включённом входе.",
        func_en: "Bitwise OR of S1 and S2, result in D.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.26",
    },
    InstrInfo {
        op: "WXOR",
        title: "WXOR — исключающее ИЛИ",
        title_en: "WXOR — bitwise XOR",
        category: Logic,
        format: "WXOR S1, S2, D",
        params: &[
            Param {
                name: "S1",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "S2",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599, реле (байт) #XXXX0",
            },
        ],
        func: "Побитовое исключающее ИЛИ над S1 и S2, результат в D при включённом входе.",
        func_en: "Bitwise exclusive OR of S1 and S2, result in D.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.27",
    },
    InstrInfo {
        op: "WNOT",
        title: "WNOT — побитовое отрицание",
        title_en: "WNOT — bitwise NOT",
        category: Logic,
        format: "WNOT S, D",
        params: &[
            Param {
                name: "S",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599, реле (байт) #XXXX0",
            },
        ],
        func: "Побитовое отрицание S, результат в D при включённом входе.",
        func_en: "Bitwise inversion of S, result in D.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.28",
    },
    // ---------------------------------------------------------- сдвиги
    InstrInfo {
        op: "SHL",
        title: "SHL — сдвиг влево",
        title_en: "SHL — shift left",
        category: Shift,
        format: "SHL S, n, D",
        params: &[
            Param {
                name: "S",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "n",
                role: Read,
                types: "Число разрядов 0-16",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599, реле (байт) #XXXX0",
            },
        ],
        func: "Сдвигает S влево на n разрядов, результат в D при включённом входе.",
        func_en: "Shifts S left by n bits, result in D.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.29",
    },
    InstrInfo {
        op: "SHR",
        title: "SHR — сдвиг вправо",
        title_en: "SHR — shift right",
        category: Shift,
        format: "SHR S, n, D",
        params: &[
            Param {
                name: "S",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "n",
                role: Read,
                types: "Число разрядов 0-16",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599, реле (байт) #XXXX0",
            },
        ],
        func: "Сдвигает S вправо на n разрядов, результат в D при включённом входе.",
        func_en: "Shifts S right by n bits, result in D.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.30",
    },
    InstrInfo {
        op: "ROL",
        title: "ROL — вращение влево",
        title_en: "ROL — rotate left",
        category: Shift,
        format: "ROL S, n, D",
        params: &[
            Param {
                name: "S",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "n",
                role: Read,
                types: "Число разрядов 0-16",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599, реле (байт) #XXXX0",
            },
        ],
        func: "Циклически сдвигает S влево на n разрядов, результат в D при включённом входе.",
        func_en: "Rotates S left by n bits, result in D.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.31",
    },
    InstrInfo {
        op: "ROR",
        title: "ROR — вращение вправо",
        title_en: "ROR — rotate right",
        category: Shift,
        format: "ROR S, n, D",
        params: &[
            Param {
                name: "S",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "n",
                role: Read,
                types: "Число разрядов 0-16",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599, реле (байт) #XXXX0",
            },
        ],
        func: "Циклически сдвигает S вправо на n разрядов, результат в D при включённом входе.",
        func_en: "Rotates S right by n bits, result in D.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.32",
    },
    // ---------------------------------------------------------- блочная передача и сравнение
    InstrInfo {
        op: "BMOV",
        title: "BMOV — блочная пересылка",
        title_en: "BMOV — block move",
        category: Transfer,
        format: "BMOV S, n, D",
        params: &[
            Param {
                name: "S",
                role: Read,
                types: "Регистр M000-M999, реле (байт) #XXXX0",
            },
            Param {
                name: "n",
                role: Read,
                types: "Число байт 1-999",
            },
            Param {
                name: "D",
                role: Write,
                types: "Регистр M000-M599, реле (байт) #XXXX0",
            },
        ],
        func: "При включённом входе пересылает n байт из S в D. Флаги не используются.",
        func_en: "Copies n bytes from S to D while the input is ON.",
        notes: &[
            "Нельзя использовать один регистр как результат нескольких инструкций.",
        ],
        source: "YRC1000 Basic Information, 12.2.33",
    },
    InstrInfo {
        op: "CMP",
        title: "CMP — сравнение",
        title_en: "CMP — compare",
        category: Compare,
        format: "CMP S1, S2",
        params: &[
            Param {
                name: "S1",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
            Param {
                name: "S2",
                role: Read,
                types: "Регистр M000-M999, десятичное 0-65535, реле (байт) #XXXX0, реле (слово) W#XXXX0",
            },
        ],
        func: "Сравнивает S1 и S2 при включённом входе; результат отражается в арифметических флагах.",
        func_en: "Compares S1 and S2; the result appears in the arithmetic flags.",
        notes: &["Флаги: переноса #51400, нуля #51401, ошибки #51402."],
        source: "YRC1000 Basic Information, 12.2.34",
    },
    // ---------------------------------------------------------- управление
    InstrInfo {
        op: "PART",
        title: "PART — начало секции программы",
        title_en: "PART — program section",
        category: Control,
        format: "PART N",
        params: &[Param {
            name: "N",
            role: Read,
            types: "1 — System Ladder, 2 — User Ladder",
        }],
        func: "Разделяет системную и пользовательскую части. PART 1 может переходить непосредственно в PART 2.",
        func_en: "Identifies system and user ladder parts. PART 1 may be followed directly by PART 2.",
        notes: &["Промежуточный END между PART 1 и PART 2 не требуется."],
        source: "YRC1000 Basic Information, 12.2.10",
    },
    InstrInfo {
        op: "END",
        title: "END — конец программы",
        title_en: "END — end of program",
        category: Control,
        format: "END",
        params: &[],
        func: "Завершает Ladder-программу.",
        func_en: "Ends the ladder program.",
        notes: &[],
        source: "YRC1000 Basic Information, 12.2.11",
    },
];

/// Описание инструкции по мнемонике.
pub fn info(op: &str) -> Option<&'static InstrInfo> {
    DB.iter().find(|i| i.op.eq_ignore_ascii_case(op))
}

/// Роль операнда с индексом `index` в инструкции `op`.
pub fn role_of(op: &str, index: usize) -> Role {
    match info(op) {
        Some(i) => i.params.get(index).map(|p| p.role).unwrap_or(Role::Read),
        // Неизвестная инструкция: считаем, что читается (безопасно для анализа).
        None => Role::Read,
    }
}

/// Язык интерфейса справочника.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}

impl InstrInfo {
    pub fn title_l(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::Ru => self.title,
            Lang::En => self.title_en,
        }
    }

    pub fn func_l(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::Ru => self.func,
            Lang::En => self.func_en,
        }
    }
}

pub fn all() -> &'static [InstrInfo] {
    DB
}

/// Список мнемоник, известных базе.
pub fn known(op: &str) -> bool {
    info(op).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_has_source_and_destination() {
        let i = info("TMR").expect("TMR");
        assert_eq!(i.format, "TMR D, S");
        assert_eq!(i.params[0].role, Role::Write);
        assert_eq!(i.params[1].role, Role::Read);
    }

    #[test]
    fn arithmetic_params_are_read_read_write() {
        for op in ["ADD", "SUB", "MUL", "DIV", "MOD", "WAND", "WOR", "WXOR"] {
            let i = info(op).unwrap_or_else(|| panic!("{op}"));
            assert_eq!(i.params.len(), 3, "{op}");
            assert_eq!(i.params[2].role, Role::Write, "{op}");
        }
    }

    #[test]
    fn every_entry_has_source() {
        for i in all() {
            assert!(i.source.contains("YRC1000"), "{}", i.op);
            assert!(!i.func.is_empty(), "{}", i.op);
        }
    }
}
