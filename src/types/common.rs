pub type Price=u64;
pub type Quantity=u64;
pub type OrderId=u128;
pub type Timestamp=u64;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Side {
    Sell,
    Buy
}
