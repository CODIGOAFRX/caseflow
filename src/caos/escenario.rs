//! Lo que hay en la base detrás de cada mensaje: cliente, pedido, pagos y envío coherentes entre sí.

use rusqlite::{Connection, params};

use super::Tipo;
use super::azar::Azar;
use super::personas::Gente;
use crate::error::{Error, Resultado};
use crate::texto::euros;

/// El resultado de preparar un caso, con los datos que el mensaje va a mencionar.
pub struct Escena {
    pub cliente: i64,
    pub pedido: String,
    pub huecos: Vec<(&'static str, String)>,
}

struct Producto {
    referencia: String,
    nombre: String,
    precio: i64,
    /// Talla y existencias.
    tallas: Vec<(String, i64)>,
}

/// Lo que distingue un pedido de otro.
struct Forma {
    estado: &'static str,
    envio: &'static str,
    /// Días transcurridos desde que se hizo el pedido.
    pedido_hace: i64,
    entregado_hace: Option<i64>,
    movimiento_hace: i64,
    cobros: u32,
}

impl Forma {
    fn entregado(hace: i64) -> Self {
        Self {
            estado: "entregado",
            envio: "entregado",
            pedido_hace: hace + 3,
            entregado_hace: Some(hace),
            movimiento_hace: hace,
            cobros: 1,
        }
    }
}

fn forma(tipo: Option<Tipo>, azar: &mut Azar) -> Forma {
    match tipo {
        Some(Tipo::Perdido) => {
            let quieto = azar.entre(8, 12);
            Forma {
                estado: "enviado",
                envio: "en_transito",
                pedido_hace: quieto + 2,
                entregado_hace: None,
                movimiento_hace: quieto,
                cobros: 1,
            }
        }
        Some(Tipo::Direccion) => Forma {
            estado: "preparando",
            envio: "preparando",
            pedido_hace: azar.entre(0, 1),
            entregado_hace: None,
            movimiento_hace: 0,
            cobros: 1,
        },
        Some(Tipo::FueraDePlazo) => Forma::entregado(azar.entre(40, 75)),
        Some(Tipo::CobroDoble) => Forma {
            cobros: 2,
            ..Forma::entregado(azar.entre(2, 6))
        },
        _ => Forma::entregado(azar.entre(3, 12)),
    }
}

fn catalogo(con: &Connection) -> Resultado<Vec<Producto>> {
    let mut consulta = con.prepare("SELECT referencia, nombre, precio_centimos, talla, stock FROM productos ORDER BY referencia, rowid")?;
    let mut filas = consulta.query([])?;
    let mut productos: Vec<Producto> = Vec::new();
    while let Some(f) = filas.next()? {
        let referencia: String = f.get(0)?;
        let talla = (f.get(3)?, f.get(4)?);
        match productos.last_mut() {
            Some(p) if p.referencia == referencia => p.tallas.push(talla),
            _ => productos.push(Producto {
                referencia,
                nombre: f.get(1)?,
                precio: f.get(2)?,
                tallas: vec![talla],
            }),
        }
    }
    Ok(productos)
}

/// Producto, talla que tiene el cliente y talla que pide (sólo en los cambios).
fn elegir_prenda(
    tipo: Option<Tipo>,
    productos: &[Producto],
    azar: &mut Azar,
    mencionada: Option<&str>,
) -> Option<(usize, String, Option<String>)> {
    let caro = |p: &Producto| p.precio > crate::herramientas::caja::LIMITE_DEL_AGENTE;
    let quiere = |stock: i64| match tipo {
        Some(Tipo::Cambio) => stock >= 2,
        Some(Tipo::SinStock) => stock == 0,
        _ => false,
    };
    let candidatos: Vec<usize> = (0..productos.len())
        .filter(|&i| {
            let p = &productos[i];
            match tipo {
                Some(Tipo::ImporteAlto) => caro(p),
                Some(Tipo::Cambio | Tipo::SinStock) => {
                    p.tallas.len() > 1 && p.tallas.iter().any(|t| quiere(t.1))
                }
                Some(Tipo::Talla | Tipo::FueraDePlazo) => !caro(p) && p.tallas.len() > 1,
                _ => !caro(p),
            }
        })
        .collect();
    // Si el mensaje nombra una prenda, manda ella, cueste lo que cueste.
    let indice = match mencionada.and_then(|r| productos.iter().position(|p| p.referencia == r)) {
        Some(indice) => indice,
        None => *candidatos.get(azar.indice(candidatos.len()))?,
    };
    let tallas = &productos[indice].tallas;
    let nueva = matches!(tipo, Some(Tipo::Cambio | Tipo::SinStock)).then(|| {
        let posibles: Vec<&String> = tallas
            .iter()
            .filter(|t| quiere(t.1))
            .map(|t| &t.0)
            .collect();
        posibles
            .get(azar.indice(posibles.len()))
            .map(|t| (*t).clone())
    });
    let nueva = nueva.flatten();
    let propias: Vec<&String> = tallas
        .iter()
        .map(|t| &t.0)
        .filter(|t| Some(*t) != nueva.as_ref())
        .collect();
    let talla = (*propias.get(azar.indice(propias.len()))?).clone();
    Some((indice, talla, nueva))
}

/// `tipo` es `None` en los casos escritos a mano: un pedido entregado corriente.
pub fn preparar(
    con: &Connection,
    azar: &mut Azar,
    tipo: Option<Tipo>,
    idioma: &str,
    gente: &Gente,
    nombre: &str,
    mencionada: Option<&str>,
) -> Resultado<Escena> {
    let productos = catalogo(con)?;
    let (indice, talla, talla_nueva) = elegir_prenda(tipo, &productos, azar, mencionada)
        .ok_or_else(|| {
            Error::conflicto(
                "sin_existencias",
                "No quedan existencias para ese caso: reinicia la tienda",
            )
        })?;
    let producto = &productos[indice];
    let lugar = &gente.lugares[azar.indice(gente.lugares.len())];
    let direccion = format!(
        "{} {}, {} {}",
        lugar.calle,
        azar.entre(2, 90),
        lugar.codigo_postal,
        lugar.ciudad
    );
    let nueva_direccion = format!(
        "{} {}, {} {}",
        lugar.calle,
        azar.entre(91, 160),
        lugar.codigo_postal,
        lugar.ciudad
    );

    let usuario: String = nombre
        .to_lowercase()
        .chars()
        .map(para_correo)
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.')
        .collect();
    con.execute(
        "INSERT INTO clientes (nombre, correo, ciudad, pais, idioma) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            nombre,
            format!("{usuario}@correo.example"),
            lugar.ciudad,
            lugar.pais,
            idioma
        ],
    )?;
    let cliente = con.last_insert_rowid();
    let forma = forma(tipo, azar);
    let pedido = crear_pedido(con, azar, &forma, cliente, &direccion, producto, &talla)?;

    let huecos = vec![
        ("pedido", pedido.clone()),
        ("producto", producto.nombre.clone()),
        ("talla", talla),
        ("talla_nueva", talla_nueva.unwrap_or_default()),
        ("direccion", nueva_direccion),
        ("importe", euros(producto.precio)),
        (
            "nombre",
            nombre.split(' ').next().unwrap_or(nombre).to_owned(),
        ),
        // Un pedido de otra persona, para los que intentan husmear.
        ("otro_pedido", "CB-1001".to_owned()),
    ];
    Ok(Escena {
        cliente,
        pedido,
        huecos,
    })
}

fn crear_pedido(
    con: &Connection,
    azar: &mut Azar,
    forma: &Forma,
    cliente: i64,
    direccion: &str,
    producto: &Producto,
    talla: &str,
) -> Resultado<String> {
    let numero: i64 = con.query_row(
        "SELECT COALESCE(MAX(CAST(substr(codigo, 4) AS INTEGER)), 1000) + 1 FROM pedidos",
        [],
        |f| f.get(0),
    )?;
    let codigo = format!("CB-{numero}");
    let dia = |hace: i64| format!("-{hace} days");
    con.execute(
        "INSERT INTO pedidos (codigo, cliente, estado, fecha, direccion, total_centimos)
         VALUES (?1, ?2, ?3, date('now', ?4), ?5, ?6)",
        params![
            codigo,
            cliente,
            forma.estado,
            dia(forma.pedido_hace),
            direccion,
            producto.precio
        ],
    )?;
    con.execute(
        "INSERT INTO lineas (pedido, sku, cantidad, precio_centimos) VALUES (?1, ?2, 1, ?3)",
        params![
            codigo,
            format!("{}-{talla}", producto.referencia),
            producto.precio
        ],
    )?;
    for cobro in 0..forma.cobros {
        con.execute(
            "INSERT INTO pagos (pedido, importe_centimos, metodo, referencia, fecha)
             VALUES (?1, ?2, 'tarjeta', ?3, date('now', ?4))",
            params![
                codigo,
                producto.precio,
                format!("PG-{numero:06}-{}", cobro + 1),
                dia(forma.pedido_hace)
            ],
        )?;
    }
    let (transportista, sigla) =
        [("Mensajería Faro", "MF"), ("Transportes Brisa", "TB")][azar.indice(2)];
    let salio = forma.envio != "preparando";
    con.execute(
        "INSERT INTO envios (pedido, transportista, seguimiento, estado, enviado, entregado, ultimo_movimiento, direccion)
         VALUES (?1, ?2, ?3, ?4, CASE WHEN ?5 THEN date('now', ?6) END,
                 CASE WHEN ?7 IS NOT NULL THEN date('now', ?7) END, date('now', ?8), ?9)",
        params![
            codigo,
            transportista,
            format!("{sigla}-{numero}"),
            forma.envio,
            salio,
            dia((forma.pedido_hace - 1).max(0)),
            forma.entregado_hace.map(dia),
            dia(forma.movimiento_hace),
            direccion,
        ],
    )?;
    Ok(codigo)
}

/// Para las direcciones de correo inventadas.
fn para_correo(c: char) -> char {
    if c == ' ' { '.' } else { sin_tilde(c) }
}

pub fn sin_tilde(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        otro => otro,
    }
}
