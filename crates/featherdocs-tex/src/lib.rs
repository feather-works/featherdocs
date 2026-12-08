//! O motor TeX do FeatherDocs. Lê o `.tex` como o TeX lê: categorias, expansão de macros, condicionais,
//! registradores e grupos com escopo. O que não é do motor (as sequências que ele não conhece, os
//! caracteres, as chaves) sai na ordem, para a camada do documento montar títulos, parágrafos e tabelas.

mod alinhamento;
mod caixas;
mod condicionais;
mod escrita;
mod leitor;
mod macros;
mod modos;
mod motor;
mod numeros;
mod parametros;
mod significado;
pub mod token;

pub use motor::Motor;
pub use token::{como_texto, Cat, Token};
