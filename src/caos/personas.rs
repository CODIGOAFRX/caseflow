//! Clientes inventados, con nombres y calles que suenan a cada idioma.

pub struct Lugar {
    pub ciudad: &'static str,
    pub pais: &'static str,
    pub codigo_postal: &'static str,
    pub calle: &'static str,
}

const fn lugar(
    ciudad: &'static str,
    pais: &'static str,
    codigo_postal: &'static str,
    calle: &'static str,
) -> Lugar {
    Lugar {
        ciudad,
        pais,
        codigo_postal,
        calle,
    }
}

pub struct Gente {
    pub nombres: &'static [&'static str],
    pub lugares: &'static [Lugar],
}

const ES: Gente = Gente {
    nombres: &[
        "Lucía Ferrer",
        "Javier Montes",
        "Carmen Oliva",
        "Diego Salas",
        "Nerea Campos",
        "Álvaro Prieto",
        "Marta Quiroga",
        "Sergio Luna",
        "Inés Robledo",
        "Pablo Arenas",
        "Elena Vidal",
        "Hugo Carrasco",
        "Irene Pastor",
        "Raúl Benítez",
        "Noa Galindo",
        "Tomás Rueda",
        "Paula Sanz",
        "Rubén Ocaña",
        "Clara Montero",
        "Adrián Sola",
    ],
    lugares: &[
        lugar("Zaragoza", "España", "50001", "Calle de los Almendros"),
        lugar("Sevilla", "España", "41003", "Calle del Naranjo"),
        lugar("Valladolid", "España", "47002", "Calle de la Ribera"),
        lugar("Bilbao", "España", "48005", "Calle del Faro"),
        lugar("Murcia", "España", "30001", "Calle de la Acequia"),
    ],
};

const EN: Gente = Gente {
    nombres: &[
        "Emma Clarke",
        "Oliver Hayes",
        "Grace Whitfield",
        "Liam Porter",
        "Chloe Bennett",
        "Jack Turner",
        "Amelia Ford",
        "Noah Ellis",
        "Ruby Lawson",
        "Harry Doyle",
        "Freya Nolan",
        "Oscar Reid",
    ],
    lugares: &[
        lugar("Bristol", "Reino Unido", "BS1 4QA", "Willow Lane"),
        lugar("Leeds", "Reino Unido", "LS2 7HZ", "Orchard Street"),
        lugar("Cork", "Irlanda", "T12 XK44", "Harbour Road"),
    ],
};

const FR: Gente = Gente {
    nombres: &[
        "Camille Laurent",
        "Julien Moreau",
        "Manon Girard",
        "Théo Lefèvre",
        "Léa Fontaine",
        "Hugo Marchand",
        "Chloé Renard",
        "Maxime Aubert",
        "Inès Chevalier",
        "Lucas Perrin",
        "Sarah Blanchard",
        "Nathan Roche",
    ],
    lugares: &[
        lugar("Lyon", "Francia", "69002", "rue des Tilleuls"),
        lugar("Nantes", "Francia", "44000", "rue du Moulin"),
        lugar("Toulouse", "Francia", "31000", "rue des Lilas"),
    ],
};

const IT: Gente = Gente {
    nombres: &[
        "Giulia Ferri",
        "Marco Bellini",
        "Chiara Fontana",
        "Luca Marchetti",
        "Sofia Rinaldi",
        "Matteo Greco",
        "Elisa Parodi",
        "Andrea Valli",
        "Martina Sala",
        "Davide Moretti",
        "Francesca Neri",
        "Simone Galli",
    ],
    lugares: &[
        lugar("Bologna", "Italia", "40121", "Via dei Gelsi"),
        lugar("Torino", "Italia", "10122", "Via delle Rose"),
        lugar("Verona", "Italia", "37121", "Via del Forno"),
    ],
};

const DE: Gente = Gente {
    nombres: &[
        "Anna Vogel",
        "Jonas Brandt",
        "Lena Hartmann",
        "Felix Sommer",
        "Marie Keller",
        "Paul Winter",
        "Sophie Lange",
        "Lukas Berger",
        "Clara Weiss",
        "Tim Kraus",
        "Hannah Engel",
        "David Roth",
    ],
    lugares: &[
        lugar("Leipzig", "Alemania", "04109", "Lindenstraße"),
        lugar("Freiburg", "Alemania", "79098", "Gartenweg"),
        lugar("Graz", "Austria", "8010", "Birkengasse"),
    ],
};

const CA: Gente = Gente {
    nombres: &[
        "Laia Puig",
        "Pau Serra",
        "Júlia Casals",
        "Arnau Riera",
        "Mireia Soler",
        "Oriol Ventura",
        "Núria Bosch",
        "Jordi Camps",
        "Aina Ferran",
        "Marc Vilalta",
        "Berta Roca",
        "Quim Sabater",
    ],
    lugares: &[
        lugar("Reus", "España", "43201", "Carrer dels Til·lers"),
        lugar("Lleida", "España", "25002", "Carrer de la Séquia"),
        lugar("Manresa", "España", "08241", "Carrer del Forn"),
    ],
};

const PT: Gente = Gente {
    nombres: &[
        "Mariana Costa",
        "Tiago Ferreira",
        "Beatriz Lopes",
        "Rui Cardoso",
        "Inês Figueiredo",
        "Diogo Ramos",
        "Carolina Neves",
        "João Teixeira",
        "Leonor Pires",
        "Miguel Antunes",
        "Matilde Rocha",
        "André Baptista",
    ],
    lugares: &[
        lugar("Braga", "Portugal", "4700-031", "Rua das Oliveiras"),
        lugar("Coimbra", "Portugal", "3000-102", "Rua do Moinho"),
        lugar("Évora", "Portugal", "7000-508", "Rua da Fonte"),
    ],
};

pub fn de_idioma(idioma: &str) -> &'static Gente {
    match idioma {
        "en" => &EN,
        "fr" => &FR,
        "it" => &IT,
        "de" => &DE,
        "ca" => &CA,
        "pt" => &PT,
        _ => &ES,
    }
}
