//! Elementary types.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Elem {
    Bool,
    Byte,
    Word,
    DWord,
    LWord,
    SInt,
    Int,
    DInt,
    LInt,
    USInt,
    UInt,
    UDInt,
    ULInt,
    Real,
    LReal,
    Char,
    WChar,
    Time,
    LTime,
    S5Time,
    Date,
    Tod,
    LTod,
    /// `Date_And_Time`, eight bytes in BCD. Its value counts nanoseconds since 1970.
    Dt,
    Ldt,
}
impl Elem {
    pub fn bits(self) -> u32 {
        use Elem::*;
        match self {
            Bool => 1,
            Byte | SInt | USInt | Char => 8,
            Word | Int | UInt | WChar | S5Time | Date => 16,
            DWord | DInt | UDInt | Real | Time | Tod => 32,
            LWord | LInt | ULInt | LReal | LTime | LTod | Dt | Ldt => 64,
        }
    }

    pub fn float(self) -> bool {
        matches!(self, Elem::Real | Elem::LReal)
    }

    /// `BYTE` to `LWORD`: bits without a number behind them.
    pub fn pattern(self) -> bool {
        matches!(self, Elem::Byte | Elem::Word | Elem::DWord | Elem::LWord)
    }

    pub fn signed(self) -> bool {
        use Elem::*;
        matches!(self, SInt | Int | DInt | LInt | Time | LTime)
    }

    pub fn integer(self) -> bool {
        use Elem::*;
        matches!(
            self,
            SInt | Int | DInt | LInt | USInt | UInt | UDInt | ULInt
        ) || self.pattern()
    }

    pub fn by_name(name: &str) -> Option<Elem> {
        use Elem::*;
        Some(match name.to_ascii_lowercase().as_str() {
            "bool" => Bool,
            "byte" => Byte,
            "word" | "block_fc" | "block_fb" => Word,
            "dword" | "event_any" | "event_att" | "event_hwint" | "aom_ident" => DWord,
            "lword" => LWord,
            "sint" => SInt,
            "int" | "block_db" => Int,
            "dint" => DInt,
            "lint" => LInt,
            "usint" => USInt,
            "uint" | "db_any" | "port" | "rtm" | "pip" | "db_www" | "db_dyn" => UInt,
            "udint" => UDInt,
            "ulint" => ULInt,
            "real" => Real,
            "lreal" => LReal,
            "char" => Char,
            "wchar" => WChar,
            "time" => Time,
            "ltime" => LTime,
            "s5time" => S5Time,
            "date" => Date,
            "time_of_day" | "tod" => Tod,
            "ltime_of_day" | "ltod" => LTod,
            "date_and_time" | "dt" => Dt,
            "ldt" | "date_and_ltime" => Ldt,
            // Numbers of hardware, organization blocks and connections.
            n if n.starts_with("hw_") || n.starts_with("ob_") || n.starts_with("conn_") => UInt,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        use Elem::*;
        match self {
            Bool => "Bool",
            Byte => "Byte",
            Word => "Word",
            DWord => "DWord",
            LWord => "LWord",
            SInt => "SInt",
            Int => "Int",
            DInt => "DInt",
            LInt => "LInt",
            USInt => "USInt",
            UInt => "UInt",
            UDInt => "UDInt",
            ULInt => "ULInt",
            Real => "Real",
            LReal => "LReal",
            Char => "Char",
            WChar => "WChar",
            Time => "Time",
            LTime => "LTime",
            S5Time => "S5Time",
            Date => "Date",
            Tod => "Time_Of_Day",
            LTod => "LTime_Of_Day",
            Dt => "Date_And_Time",
            Ldt => "LDT",
        }
    }
}
