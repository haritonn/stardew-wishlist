use serde::Deserialize;

pub(crate) enum CardError {
    EmptyName,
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

pub(crate) struct Currency(u32);

pub(crate) struct WishCard {
    category: Category,
    name: String,
    budget: Option<Currency>,
}

impl WishCard {
    pub(crate) fn new(
        category: Category,
        name: &str,
        budget: Option<Currency>,
    ) -> Result<Self, CardError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(CardError::EmptyName);
        }
        Ok(Self {
            category,
            name: name.to_owned(),
            budget,
        })
    }

    pub(crate) fn into_parts(self) -> (Category, String, Option<Currency>) {
        (self.category, self.name, self.budget)
    }
}
