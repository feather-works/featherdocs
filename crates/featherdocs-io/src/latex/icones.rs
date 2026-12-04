//! Os ícones do `fontawesome5`/`fontawesome6` (`\faCircleInfo`…) como desenhos nossos, na grade de 24
//! do catálogo de ícones da suíte, na cor do texto em volta. Só os que os modelos usam (as marcas, como `\\faGithub`, não).

/// O SVG do ícone `\nome` na cor `cor` (`#rrggbb`); `None` se não temos esse ícone.
pub(super) fn svg(nome: &str, cor: &str) -> Option<String> {
    let traco = |d: &str, c: &str, w: f32| format!(r#"<path d="{d}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>"#);
    let corpo = match nome {
        "faCircleInfo" | "faInfoCircle" => format!(r#"<circle cx="12" cy="12" r="10.5" fill="{cor}"/>{}"#, traco("M12 11v6 M12 7.4h.01", "#ffffff", 2.6)),
        "faCircleExclamation" | "faExclamationCircle" => format!(r#"<circle cx="12" cy="12" r="10.5" fill="{cor}"/>{}"#, traco("M12 6.5v6.5 M12 17h.01", "#ffffff", 2.6)),
        "faTriangleExclamation" | "faExclamationTriangle" => format!(r#"<path d="M12 2.5L1.5 21h21Z" fill="{cor}" stroke="{cor}" stroke-width="2" stroke-linejoin="round"/>{}"#, traco("M12 9v5.5 M12 17.8h.01", "#ffffff", 2.4)),
        "faExclamation" => traco("M12 3.5v11 M12 20h.01", cor, 3.2),
        "faLightbulb" => traco("M9.5 18h5 M10.5 21h3 M12 3a6 6 0 0 0-3.6 10.8c.7.5 1.1 1.3 1.1 2.1v.1h5v-.1c0-.8.4-1.6 1.1-2.1A6 6 0 0 0 12 3z", cor, 2.0),
        // Os do cabeçalho de currículo e de listas (`moderncv`, `altacv`): contato, endereço, marcas de lista.
        "faPhone" | "faPhoneAlt" | "faMobile" | "faMobileAlt" | "faMobileScreen" => traco("M5 3h4l2 5-2.5 1.5a11 11 0 0 0 6 6L16 13l5 2v4a2 2 0 0 1-2 2A16 16 0 0 1 3 5a2 2 0 0 1 2-2z", cor, 2.0),
        "faEnvelope" | "faEnvelopeOpen" | "faAt" => traco("M3 5.5h18v13H3z M3 6l9 7 9-7", cor, 2.0),
        "faGlobe" | "faGlobeAmericas" | "faGlobeEurope" | "faLink" => traco("M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18z M3 12h18 M12 3a14 14 0 0 1 0 18 M12 3a14 14 0 0 0 0 18", cor, 1.8),
        "faMapMarker" | "faMapMarkerAlt" | "faLocationDot" | "faMapPin" => traco("M12 21.5s-7-6.5-7-12a7 7 0 0 1 14 0c0 5.5-7 12-7 12z M12 9.5h.01", cor, 2.2),
        "faHome" | "faHouse" => traco("M3 11l9-8 9 8 M5.5 9v12h13V9", cor, 2.0),
        "faStar" => format!(r#"<path d="M12 2.5l2.9 6.1 6.6.7-4.9 4.5 1.4 6.5L12 17l-6 3.3 1.4-6.5-4.9-4.5 6.6-.7z" fill="{cor}"/>"#),
        "faCheck" => traco("M4 12.5l5 5L20 6.5", cor, 2.6),
        "faTimes" | "faXmark" => traco("M6 6l12 12 M18 6L6 18", cor, 2.6),
        "faCalendar" | "faCalendarAlt" | "faCalendarDays" => traco("M4 5h16v16H4z M4 10h16 M8 3v4 M16 3v4", cor, 2.0),
        "faUser" => traco("M12 4a4 4 0 1 0 0 8a4 4 0 1 0 0-8z M4 21a8 8 0 0 1 16 0", cor, 2.0),
        "faCircle" => format!(r#"<circle cx="12" cy="12" r="8" fill="{cor}"/>"#),
        _ => return None,
    };
    Some(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24">{corpo}</svg>"#))
}
