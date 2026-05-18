

#[derive(Clone,Debug,PartialEq,Eq,Copy)]
pub enum OrderStatus{
    Open,
    ParliallyFilled,
    Filled,
    Cancelled
}