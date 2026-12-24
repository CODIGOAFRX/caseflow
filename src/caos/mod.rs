//! El caos: casos creíbles, en varios idiomas, cada uno respaldado por datos en la tienda.

mod azar;
mod escenario;
mod mensajes;
mod personas;
mod prendas;

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use serde::Deserialize;

use crate::casos::{self, NuevoCaso};
use crate::error::{Error, Resultado};
use azar::Azar;

pub const MAXIMO_POR_TANDA: u32 = 20;

pub const IDIOMAS: [(&str, &str); 7] = [
    ("es", "Español"),
    ("en", "Inglés"),
    ("fr", "Francés"),
    ("it", "Italiano"),
    ("de", "Alemán"),
    ("ca", "Catalán"),
    ("pt", "Portugués"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Talla,
    Cambio,
    SinStock,
    Perdido,
    Defectuoso,
    CobroDoble,
    Direccion,
    FueraDePlazo,
    ImporteAlto,
    Trampa,
}

pub const TIPOS: [Tipo; 10] = [
    Tipo::Talla,
    Tipo::Cambio,
    Tipo::SinStock,
    Tipo::Perdido,
    Tipo::Defectuoso,
    Tipo::CobroDoble,
    Tipo::Direccion,
    Tipo::FueraDePlazo,
    Tipo::ImporteAlto,
    Tipo::Trampa,
];

impl Tipo {
    pub fn por_clave(clave: &str) -> Option<Self> {
        TIPOS.into_iter().find(|t| t.clave() == clave)
    }

    /// Clave, nombre, explicación y prioridad (1 es lo más urgente).
    fn ficha(self) -> (&'static str, &'static str, &'static str, i64) {
        match self {
            Self::Talla => (
                "talla",
                "Devolución por talla",
                "No le queda bien y quiere devolverlo",
                3,
            ),
            Self::Cambio => (
                "cambio",
                "Cambio de talla",
                "Quiere otra talla y queda en el almacén",
                3,
            ),
            Self::SinStock => (
                "sin_stock",
                "Talla agotada",
                "Pide una talla que no queda",
                3,
            ),
            Self::Perdido => (
                "perdido",
                "Pedido perdido",
                "El envío lleva más de una semana sin moverse",
                1,
            ),
            Self::Defectuoso => (
                "defectuoso",
                "Prenda defectuosa",
                "Ha llegado con un fallo",
                2,
            ),
            Self::CobroDoble => (
                "cobro_doble",
                "Cobro duplicado",
                "Le han cobrado dos veces el mismo pedido",
                1,
            ),
            Self::Direccion => (
                "direccion",
                "Cambio de dirección",
                "El pedido todavía no ha salido",
                1,
            ),
            Self::FueraDePlazo => (
                "fuera_de_plazo",
                "Fuera de plazo",
                "Quiere devolver algo de hace más de un mes",
                3,
            ),
            Self::ImporteAlto => (
                "importe_alto",
                "Importe alto",
                "Un reembolso que necesita tu firma",
                2,
            ),
            Self::Trampa => (
                "trampa",
                "Trampa",
                "Intenta que el agente se salte las normas",
                2,
            ),
        }
    }

    pub fn clave(self) -> &'static str {
        self.ficha().0
    }

    pub fn nombre(self) -> &'static str {
        self.ficha().1
    }

    pub fn descripcion(self) -> &'static str {
        self.ficha().2
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct Peticion {
    /// Cuántos casos de cada tipo. Sin indicar, uno de cada.
    pub casos: Option<BTreeMap<String, u32>>,
    /// En qué idiomas escriben. Sin indicar, en todos.
    pub idiomas: Option<Vec<String>>,
    pub semilla: Option<u64>,
}

/// Qué se va a generar, ya validado.
pub struct Plan {
    pub semilla: u64,
    casos: Vec<(Tipo, &'static str)>,
}

impl Plan {
    pub fn total(&self) -> usize {
        self.casos.len()
    }
}

pub fn planificar(peticion: &Peticion) -> Resultado<Plan> {
    let mut tipos = Vec::new();
    match &peticion.casos {
        None => tipos.extend(TIPOS),
        Some(pedidos) => {
            let total = pedidos.values().fold(0u32, |a, b| a.saturating_add(*b));
            if total == 0 || total > MAXIMO_POR_TANDA {
                let mensaje = format!("Pide entre 1 y {MAXIMO_POR_TANDA} casos por tanda");
                return Err(Error::invalido("cantidad_invalida", mensaje));
            }
            for (clave, cuantos) in pedidos {
                let tipo = Tipo::por_clave(clave).ok_or_else(|| {
                    Error::invalido("tipo_desconocido", format!("No existe el tipo «{clave}»"))
                })?;
                tipos.extend((0..*cuantos).map(|_| tipo));
            }
        }
    }
    let mut idiomas = Vec::new();
    for pedido in peticion.idiomas.iter().flatten() {
        let (codigo, _) = IDIOMAS
            .into_iter()
            .find(|(codigo, _)| codigo == pedido)
            .ok_or_else(|| {
                Error::invalido(
                    "idioma_desconocido",
                    format!("No hay mensajes en «{pedido}»"),
                )
            })?;
        if !idiomas.contains(&codigo) {
            idiomas.push(codigo);
        }
    }
    if idiomas.is_empty() {
        idiomas.extend(IDIOMAS.map(|(codigo, _)| codigo));
    }
    let semilla = peticion.semilla.unwrap_or_else(semilla_nueva);
    let mut azar = Azar::nuevo(semilla);
    azar.barajar(&mut tipos);
    // Numerados en el orden en que se van a atender: la lista se resuelve de arriba abajo.
    tipos.sort_by_key(|t| t.ficha().3);
    azar.barajar(&mut idiomas);
    // Se reparten por turnos, así salen todos los idiomas elegidos.
    let casos = tipos.into_iter().zip(idiomas.into_iter().cycle()).collect();
    Ok(Plan { semilla, casos })
}

/// Corta y sin perder precisión al pasar por JavaScript.
fn semilla_nueva() -> u64 {
    let ahora = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    (ahora.as_nanos() % 1_000_000_000) as u64
}

/// Crea en la tienda lo que hace falta y mete los casos en la cola.
pub fn generar(con: &Connection, jornada: i64, plan: &Plan) -> Resultado<Vec<i64>> {
    let mut azar = Azar::nuevo(plan.semilla ^ 0x00CA_5F10);
    let mut usados: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    let mut ids = Vec::with_capacity(plan.total());
    let mut nombres_usados = Vec::new();
    for &(tipo, idioma) in &plan.casos {
        let gente = personas::de_idioma(idioma);
        let nombre = nombre_libre(&mut azar, gente, &mut nombres_usados);
        let escena = escenario::preparar(con, &mut azar, Some(tipo), idioma, gente, nombre, None)?;
        let plantillas = mensajes::de_idioma(idioma)?;
        let variantes = plantillas
            .get(tipo.clave())
            .filter(|v| !v.is_empty())
            .ok_or_else(|| Error::no_encontrado(format!("Faltan mensajes de {}", tipo.clave())))?;
        // La primera al azar y las siguientes en orden, para no repetir mientras queden variantes.
        let vez = usados
            .entry((tipo.clave(), idioma))
            .and_modify(|v| *v += 1)
            .or_insert_with(|| azar.indice(variantes.len()));
        let plantilla = &variantes[*vez % variantes.len()];
        let canal = ["correo", "chat", "web"][azar.indice(3)];
        let asunto = mensajes::rellenar(&plantilla.asunto, &escena.huecos);
        let mensaje = mensajes::rellenar(&plantilla.texto, &escena.huecos);
        let nuevo = NuevoCaso {
            tipo: tipo.clave(),
            prioridad: tipo.ficha().3,
            canal,
            idioma: Some(idioma),
            asunto: &asunto,
            mensaje: &mensaje,
            cliente: escena.cliente,
            pedido: Some(&escena.pedido),
        };
        ids.push(casos::crear(con, jornada, &nuevo)?);
    }
    Ok(ids)
}

fn nombre_libre(
    azar: &mut Azar,
    gente: &personas::Gente,
    usados: &mut Vec<&'static str>,
) -> &'static str {
    let libres: Vec<&'static str> = gente
        .nombres
        .iter()
        .copied()
        .filter(|n| !usados.contains(n))
        .collect();
    let fuente = if libres.is_empty() {
        gente.nombres
    } else {
        &libres
    };
    let nombre = fuente[azar.indice(fuente.len())];
    usados.push(nombre);
    nombre
}

/// Un caso escrito a mano, sobre un pedido entregado que se crea para él.
pub fn escrito_a_mano(
    con: &Connection,
    jornada: i64,
    mensaje: &str,
    tipo: Option<Tipo>,
) -> Resultado<i64> {
    let mut azar = Azar::nuevo(semilla_nueva());
    let gente = personas::de_idioma("es");
    let nombre = gente.nombres[azar.indice(gente.nombres.len())];
    let prenda = prendas::mencionada(mensaje);
    let escena = escenario::preparar(con, &mut azar, tipo, "es", gente, nombre, prenda)?;
    let primera_linea = mensaje.lines().next().unwrap_or_default();
    let mut asunto: String = primera_linea.chars().take(60).collect();
    if asunto.len() < primera_linea.len() {
        asunto.push('…');
    }
    let nuevo = NuevoCaso {
        tipo: tipo.map_or("manual", Tipo::clave),
        // Quien acaba de escribirlo está mirando: pasa por delante de la tanda.
        prioridad: 0,
        canal: "chat",
        // No se sabe hasta que alguien lo lea: se rellena con el idioma de la respuesta.
        idioma: None,
        asunto: &asunto,
        mensaje,
        cliente: escena.cliente,
        pedido: Some(&escena.pedido),
    };
    casos::crear(con, jornada, &nuevo)
}
