pub type Price = u64;
pub type Quantity = u64;
pub type OrderId = u128;
pub type TradeId = u128;
pub type UserId = u64;
pub type Timestamp = u64;
pub type Symbol = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderLocation {
    pub symbol: Symbol,
    pub side: Side,
    pub price: Price,
}

impl OrderLocation {
    pub fn new(symbol: Symbol, side: Side, price: Price) -> Self {
        Self {
            symbol,
            side,
            price,
        }
    }
}
