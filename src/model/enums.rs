use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! int_enum {
    ($name:ident { $first:ident = $first_val:expr, $($variant:ident = $val:expr),* $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        #[repr(i32)]
        pub enum $name {
            #[default]
            $first = $first_val,
            $($variant = $val,)*
        }

        impl $name {
            pub fn from_i32(v: i32) -> Self {
                match v {
                    $first_val => Self::$first,
                    $($val => Self::$variant,)*
                    _ => Self::default(),
                }
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_i32(*self as i32)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let v = i32::deserialize(deserializer)?;
                Ok(Self::from_i32(v))
            }
        }
    };
}

int_enum!(EnumDisplayArea {
    OneWeek = 0,
    OneMonth = 1,
    NearDays = 2,
});

int_enum!(EnumRunMode {
    Full = 0,
    Simplify = 1,
});

int_enum!(EnumSwitchingMode {
    Order = 0,
    Random = 1,
});

int_enum!(EnumSwitchingFrequency {
    None = 0,
    EveryDay = 1,
    EveryWeek = 2,
    EveryMonth = 3,
    EveryBoot = 4,
});

int_enum!(EnumTodayStyle {
    Circle = 0,
    Highlight = 1,
});

int_enum!(EnumViewMode {
    List = 0,
    Thumbnail = 1,
});

int_enum!(EnumWallpaperStyle {
    Tensile = 0,
    KeepSize = 1,
    KeepProportion = 2,
});

int_enum!(EnumWallpaperAlignment {
    LeftTop = 0,
    Top = 1,
    RightTop = 2,
    Left = 3,
    Center = 4,
    Right = 5,
    LeftBottom = 6,
    Bottom = 7,
    RightBottom = 8,
    Spelling = 9,
});

int_enum!(EnumWallpaperAlignmentGeometric {
    WidthEqualAndTop = 0,
    WidthEqualAndCenter = 1,
    WidthEqualAndBottom = 2,
    HieghtEqualAndLeft = 3,
    HieghtEqualAndCenter = 4,
    HieghtEqualAndRight = 5,
});

int_enum!(EnumWeekOrder {
    Sunday = 0,
    Monday = 1,
    Saturday = 2,
});

int_enum!(EnumWeekStyle {
    Chinese = 0,
    CnZy = 1,
    Cn = 2,
    English = 3,
    En = 4,
});

/// 农历显示位置（对应 AnchorStyles.Bottom / Right，其余值按 Bottom 处理）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CnSpace {
    Right,
    #[default]
    Bottom,
}

impl CnSpace {
    pub fn from_i32(v: i32) -> Self {
        // WinForms AnchorStyles: Top=1, Bottom=2, Left=4, Right=8, None=0
        if v == 8 || v == 12 { Self::Right } else { Self::Bottom }
    }
    pub fn as_i32(self) -> i32 {
        match self { Self::Right => 8, Self::Bottom => 2 }
    }
}
