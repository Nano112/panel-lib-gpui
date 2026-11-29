//! The Kotlin <-> Rust UI protocol: Kotlin sends the whole overlay tree as JSON when it changes,
//! Rust returns widget events (keyed by "panelId/widgetId") that Kotlin drains every frame.
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub struct UiTree {
    pub menus: Vec<MenuSpec>,
    pub panels: Vec<PanelSpec>,
    pub modal: Option<ModalSpec>,
    pub accent: Option<String>,
    pub status: Option<String>,
}

#[derive(Deserialize, Clone, PartialEq, Debug)]
pub struct MenuSpec {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub items: Vec<MenuItemSpec>,
}

#[derive(Deserialize, Clone, PartialEq, Debug)]
pub struct MenuItemSpec {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub checked: Option<bool>,
    #[serde(default)]
    pub separator: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, Clone, PartialEq, Debug)]
pub struct PanelSpec {
    pub id: String,
    pub title: String,
    #[serde(default = "default_w")]
    pub w: f32,
    #[serde(default = "default_h")]
    pub h: f32,
    #[serde(default)]
    pub body: Vec<Node>,
}

fn default_w() -> f32 {
    320.
}
fn default_h() -> f32 {
    420.
}

#[derive(Deserialize, Clone, PartialEq, Debug)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Node {
    Text {
        s: String,
        #[serde(default)]
        dim: bool,
    },
    Heading {
        s: String,
    },
    Button {
        id: String,
        label: String,
        #[serde(default)]
        variant: Option<String>,
    },
    Checkbox {
        id: String,
        label: String,
        checked: bool,
    },
    Input {
        id: String,
        #[serde(default)]
        value: String,
        #[serde(default)]
        placeholder: String,
    },
    Progress {
        value: f32,
    },
    Tag {
        s: String,
        #[serde(default)]
        kind: Option<String>,
    },
    KeyValue {
        k: String,
        v: String,
    },
    Row {
        #[serde(default)]
        children: Vec<Node>,
    },
    Separator,
}

#[derive(Deserialize, Clone, PartialEq, Debug)]
pub struct ModalSpec {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub message: String,
    #[serde(default = "confirm_label")]
    pub confirm: String,
    #[serde(default = "cancel_label")]
    pub cancel: String,
    #[serde(default)]
    pub danger: bool,
}

fn confirm_label() -> String {
    "Confirm".into()
}
fn cancel_label() -> String {
    "Cancel".into()
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct UiEvent {
    pub kind: &'static str,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<serde_json::Value>,
}

impl UiEvent {
    pub fn new(kind: &'static str, id: impl Into<String>) -> Self {
        Self { kind, id: id.into(), value: None }
    }
    pub fn with(mut self, value: impl Into<serde_json::Value>) -> Self {
        self.value = Some(value.into());
        self
    }
}
