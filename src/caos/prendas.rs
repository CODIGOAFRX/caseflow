//! Qué prenda menciona un mensaje escrito a mano, para que el pedido que se crea la contenga.
//! No entiende el mensaje: busca nombres de prendas en siete idiomas y se queda con el primero.

/// Referencia y formas de nombrarla, sin tildes y en minúsculas. El plural con «s» se prueba solo.
/// Las de varias palabras evitan falsos amigos («hat» es «tiene» en alemán, «abito» es «vivo» en italiano).
const PRENDAS: [(&str, &str); 14] = [
    (
        "CB-JER-01",
        "jersey,jerseis,sueter,sweater,jumper,pullover,pull-over,le pull,un pull,mon pull,ce pull,maglione,maglia,camisola",
    ),
    (
        "CB-ABR-02",
        "abrigo,coat,manteau,cappotto,mantel,abric,casaco",
    ),
    ("CB-CAM-03", "camisa,blusa,shirt,chemise,camicia,hemd"),
    (
        "CB-PAN-04",
        "pantalon,pantalones,vaquero,jeans,trousers,pants,pantaloni,hose,calcas,texans",
    ),
    (
        "CB-VES-05",
        "vestido,dress,une robe,la robe,ma robe,vestito,l abito,un abito,kleid,vestit",
    ),
    (
        "CB-FAL-06",
        "falda,skirt,jupe,gonna,der rock,den rock,ein rock,einen rock,faldilla,saia",
    ),
    (
        "CB-CHA-07",
        "chaqueta,cazadora,jacket,une veste,la veste,ma veste,blouson,giacca,giubbotto,jacke,jaqueta,blusao",
    ),
    (
        "CB-CTA-08",
        "camiseta,t-shirt,tshirt,t shirt,tee-shirt,tee shirt,maglietta,samarreta,samarretes",
    ),
    (
        "CB-SUD-09",
        "sudadera,hoodie,hoody,sweatshirt,le sweat,un sweat,mon sweat,felpa,kapuzenpulli,dessuadora",
    ),
    (
        "CB-BOT-10",
        "bota,boot,botte,stivale,stivali,stiefel,botes,botins",
    ),
    (
        "CB-ZAP-11",
        "zapatilla,zapato,deportivas,sneaker,trainers,shoe,baskets,chaussure,scarpe,turnschuh,turnschuhe,schuhe,sabatilles,sapatilha,sapato,tenis",
    ),
    (
        "CB-GOR-12",
        "gorro,gorra,beanie,my hat,the hat,a hat,bonnet,berretto,cappello,mutze,barret",
    ),
    ("CB-BUF-13", "bufanda,scarf,echarpe,sciarpa,schal,cachecol"),
    ("CB-PAR-14", "parka,anorak"),
];

/// Finales de palabra compuesta en alemán: «Winterjacke», «Lederstiefel».
const COMPUESTOS: [(&str, &str); 7] = [
    ("jacke", "CB-CHA-07"),
    ("stiefel", "CB-BOT-10"),
    ("mantel", "CB-ABR-02"),
    ("mutze", "CB-GOR-12"),
    ("pullover", "CB-JER-01"),
    ("kleid", "CB-VES-05"),
    ("schuhe", "CB-ZAP-11"),
];

pub fn mencionada(mensaje: &str) -> Option<&'static str> {
    let texto = normalizar(mensaje);
    let sueltas = PRENDAS.iter().flat_map(|(referencia, formas)| {
        let texto = &texto;
        formas.split(',').flat_map(move |forma| {
            [format!(" {forma} "), format!(" {forma}s ")]
                .into_iter()
                .filter_map(move |buscada| Some((texto.find(&buscada)?, *referencia)))
        })
    });
    let compuestas = COMPUESTOS.iter().filter_map(|(final_, referencia)| {
        let donde = texto.find(&format!("{final_} "))?;
        // La posición que cuenta es la del principio de la palabra compuesta.
        Some((texto[..donde].rfind(' ')?, *referencia))
    });
    sueltas
        .chain(compuestas)
        .min_by_key(|(posicion, _)| *posicion)
        .map(|(_, referencia)| referencia)
}

/// Palabras en minúsculas y sin tildes, separadas por un espacio y con otro en cada extremo.
fn normalizar(mensaje: &str) -> String {
    let limpio: String = mensaje
        .to_lowercase()
        .chars()
        .map(super::escenario::sin_tilde)
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                ' '
            }
        })
        .collect();
    let palabras: Vec<&str> = limpio.split_whitespace().collect();
    format!(" {} ", palabras.join(" "))
}
