//! Products and recipes shared by the simulator, the website and the assistant.

use serde::Deserialize;

#[derive(Deserialize)]
pub struct Catalog {
    pub departments: Vec<Department>,
    pub products: Vec<Product>,
    pub recipes: Vec<Recipe>,
}

#[derive(Deserialize)]
pub struct Department {
    pub id: String,
    pub name: String,
    pub color: String,
}

#[derive(Deserialize)]
pub struct Product {
    pub id: String,
    pub name: String,
    pub department: String,
}

#[derive(Deserialize)]
pub struct Recipe {
    pub id: String,
    pub name: String,
    pub serves: u8,
    pub aliases: Vec<String>,
    pub items: Vec<String>,
}

pub fn catalog() -> Catalog {
    serde_json::from_str(include_str!("../../../catalog/store.json")).expect("the catalog is valid")
}
