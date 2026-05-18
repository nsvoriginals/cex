

#[derive(Clone,Debug,PartialEq,Eq,Copy)]
pub enum OrderStatus{
    Open,
    PartiallyFilled,
    Filled,
    Cancelled
}