//! 자료 종류.

use serde::Serialize;

/// 자료 종류. manifest 와 자료 파일, 화면에는 우리말 이름(name)으로 적는다: 이름을 바꾸면 있는 자료를 읽지 못한다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub enum Kind {
    #[serde(rename = "역본")]
    Version,
    #[serde(rename = "원어분석")]
    Original,
    #[serde(rename = "사전")]
    Dictionary,
    #[serde(rename = "주석")]
    Commentary,
    #[serde(rename = "참조")]
    Reference,
    #[serde(rename = "문헌")]
    Literature,
    /// 서재의 책: 문헌처럼 넣지만 성경과 잇지 않는다(성구 색인 없음, 글 속 성구를 링크로 만들지 않음)
    #[serde(rename = "책")]
    Book,
}

impl Kind {
    pub const ALL: [Kind; 7] =
        [Kind::Version, Kind::Original, Kind::Dictionary, Kind::Commentary, Kind::Reference, Kind::Literature, Kind::Book];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Version => "역본",
            Kind::Original => "원어분석",
            Kind::Dictionary => "사전",
            Kind::Commentary => "주석",
            Kind::Reference => "참조",
            Kind::Literature => "문헌",
            Kind::Book => "책",
        }
    }

    pub fn from_name(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == name)
    }

    /// 절 단위 자료인가(역본, 원어분석)
    pub fn has_verses(self) -> bool {
        matches!(self, Kind::Version | Kind::Original)
    }

    /// 항목으로 읽는 자료인가(사전, 문헌, 서재의 책)
    pub fn has_entries(self) -> bool {
        matches!(self, Kind::Dictionary | Kind::Literature | Kind::Book)
    }

    /// 글이 있어 통합 검색에 넣고 서재에 꽂는 자료인가(주석, 사전, 문헌, 서재의 책)
    pub fn has_texts(self) -> bool {
        self == Kind::Commentary || self.has_entries()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 화면에 넘기는 값과 자료 파일에 적는 이름이 같다
    #[test]
    fn serialized_value_is_the_name() {
        for k in Kind::ALL {
            assert_eq!(serde_json::to_value(k).unwrap(), k.name());
            assert_eq!(Kind::from_name(k.name()), Some(k));
        }
        assert_eq!(Kind::from_name("지도"), None);
    }
}
