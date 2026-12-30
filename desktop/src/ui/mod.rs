pub mod chat_list;
pub mod header_kpis;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Overview,
    Charts,
    Chats,
}
