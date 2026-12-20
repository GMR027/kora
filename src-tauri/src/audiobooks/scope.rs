use serde::{Deserialize, Serialize};

/// Alcance de una generación. En EPUB `section` es el índice del capítulo; en
/// PDF es el número de página. Los offsets de `selection` son unidades UTF-16
/// sobre el texto visible de esa sección, igual que en las anotaciones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AudiobookScope {
    Chapter {
        section: usize,
    },
    Selection {
        section: usize,
        start: usize,
        end: usize,
    },
    /// Varios capítulos elegidos a mano, en el orden del libro.
    Chapters {
        sections: Vec<usize>,
    },
    FullBook,
}

impl AudiobookScope {
    /// Índices que hay que leer de un libro con `total` secciones, en orden y
    /// sin repetidos. Un índice fuera de rango es un error, no se ignora.
    pub fn indices(&self, total: usize) -> crate::error::Result<Vec<usize>> {
        let mut indices = match self {
            Self::FullBook => (0..total).collect(),
            Self::Chapter { section } | Self::Selection { section, .. } => vec![*section],
            Self::Chapters { sections } => sections.clone(),
        };
        indices.sort_unstable();
        indices.dedup();
        if let Some(out) = indices.iter().find(|index| **index >= total) {
            return Err(crate::error::KoraError::InvalidInput(format!(
                "la sección {} está fuera del libro",
                out + 1
            )));
        }
        Ok(indices)
    }

    pub fn label(&self) -> String {
        match self {
            Self::Chapter { section } => format!("capítulo {}", section + 1),
            Self::Selection {
                section,
                start,
                end,
            } => format!("selección {start}-{end} de la sección {}", section + 1),
            Self::Chapters { sections } => format!("{} capítulos", sections.len()),
            Self::FullBook => "libro completo".to_string(),
        }
    }
}

/// Texto resuelto de una sección, con el ancla necesaria para el manifiesto.
#[derive(Debug, Clone)]
pub struct SourceSection {
    pub section: usize,
    pub title: String,
    pub text: String,
    pub offset_start: usize,
    pub offset_end: usize,
}

impl SourceSection {
    pub fn utf16_len(&self) -> usize {
        self.text.encode_utf16().count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_lists_are_ordered_and_bounded() {
        let scope: AudiobookScope =
            serde_json::from_str(r#"{"kind":"chapters","sections":[4,1,4]}"#).expect("chapters");
        assert_eq!(scope.indices(5).expect("rango"), vec![1, 4]);
        assert!(scope.indices(4).is_err());
        assert_eq!(
            AudiobookScope::FullBook.indices(3).expect("todo"),
            vec![0, 1, 2]
        );
    }

    #[test]
    fn scope_deserializes_from_the_frontend_shape() {
        let chapter: AudiobookScope =
            serde_json::from_str(r#"{"kind":"chapter","section":2}"#).expect("chapter");
        assert_eq!(chapter, AudiobookScope::Chapter { section: 2 });

        let selection: AudiobookScope =
            serde_json::from_str(r#"{"kind":"selection","section":1,"start":10,"end":40}"#)
                .expect("selection");
        assert_eq!(
            selection,
            AudiobookScope::Selection {
                section: 1,
                start: 10,
                end: 40
            }
        );

        let full: AudiobookScope = serde_json::from_str(r#"{"kind":"fullBook"}"#).expect("full");
        assert_eq!(full, AudiobookScope::FullBook);
    }
}
