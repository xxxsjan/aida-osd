#[derive(Debug, Clone)]
pub struct BarSpec {
    pub width: f32,
    pub background: u32,
    pub groups: Vec<GroupSpec>,
    pub placeholder: Option<PlaceholderSpec>,
}

#[derive(Debug, Clone)]
pub struct GroupSpec {
    pub label: String,
    pub width: f32,
    pub justify_between: bool,
    pub items: Vec<ItemSpec>,
}

#[derive(Debug, Clone)]
pub struct ItemSpec {
    pub text: String,
    pub color: u32,
}

#[derive(Debug, Clone)]
pub struct PlaceholderSpec {
    pub text: String,
    pub color: u32,
}
