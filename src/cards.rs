use serde::Deserialize;
use url::Url;

pub(crate) enum CardError {
    EmptyName,
    InvalidUrl,
    NegativePrice,
    InvalidPriceRange,
    InvalidWishStrength,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Category {
    Together,
    Gift,
}

impl Category {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            Self::Together => "together",
            Self::Gift => "gift",
        }
    }
}

pub(crate) struct WishCard {
    category: Category,
    name: String,
    note: Option<String>,
    url: Option<Url>,
    price_kopecks: Option<i64>,
    price_max_kopecks: Option<i64>,
    // The value counts half-hearts.
    wish_strength: Option<i64>,
}

impl WishCard {
    pub(crate) fn new(
        category: Category,
        name: &str,
        note: Option<String>,
        url: Option<&str>,
        price_kopecks: Option<i64>,
        price_max_kopecks: Option<i64>,
        wish_strength: Option<i64>,
    ) -> Result<Self, CardError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(CardError::EmptyName);
        }
        let url = normalize_url(url)?;
        if [price_kopecks, price_max_kopecks]
            .into_iter()
            .flatten()
            .any(|price| price < 0)
        {
            return Err(CardError::NegativePrice);
        }
        if price_max_kopecks.is_some_and(|max| price_kopecks.is_none_or(|min| min > max)) {
            return Err(CardError::InvalidPriceRange);
        }
        if wish_strength.is_some_and(|strength| !(0..=10).contains(&strength)) {
            return Err(CardError::InvalidWishStrength);
        }
        Ok(Self {
            category,
            name: name.to_owned(),
            note,
            url,
            price_kopecks,
            price_max_kopecks,
            wish_strength,
        })
    }

    pub(crate) fn category(&self) -> &Category {
        &self.category
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub(crate) fn url(&self) -> Option<&str> {
        self.url.as_ref().map(Url::as_str)
    }

    pub(crate) fn price_kopecks(&self) -> Option<i64> {
        self.price_kopecks
    }

    pub(crate) fn price_max_kopecks(&self) -> Option<i64> {
        self.price_max_kopecks
    }

    pub(crate) fn wish_strength(&self) -> Option<i64> {
        self.wish_strength
    }
}

fn normalize_url(input: Option<&str>) -> Result<Option<Url>, CardError> {
    let Some(input) = input.map(str::trim).filter(|input| !input.is_empty()) else {
        return Ok(None);
    };

    let url = Url::parse(input).map_err(|_| CardError::InvalidUrl)?;
    if !matches!(url.scheme(), "http" | "https") || !url.has_host() {
        return Err(CardError::InvalidUrl);
    }

    Ok(Some(url))
}
