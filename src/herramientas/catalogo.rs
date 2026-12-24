//! Las once herramientas de la tienda: nombre, zona de la oficina y esquema que ve el modelo.

use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Herramienta {
    ConsultarPedido,
    ConsultarPolitica,
    ConsultarStock,
    CrearDevolucion,
    CambiarTalla,
    ReenviarPedido,
    CambiarDireccion,
    EmitirReembolso,
    EscalarAPersona,
    ResponderCliente,
    CerrarCaso,
}

pub const TODAS: [Herramienta; 11] = [
    Herramienta::ConsultarPedido,
    Herramienta::ConsultarPolitica,
    Herramienta::ConsultarStock,
    Herramienta::CrearDevolucion,
    Herramienta::CambiarTalla,
    Herramienta::ReenviarPedido,
    Herramienta::CambiarDireccion,
    Herramienta::EmitirReembolso,
    Herramienta::EscalarAPersona,
    Herramienta::ResponderCliente,
    Herramienta::CerrarCaso,
];

impl Herramienta {
    pub fn por_nombre(nombre: &str) -> Option<Self> {
        TODAS.into_iter().find(|h| h.nombre() == nombre)
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::ConsultarPedido => "consultar_pedido",
            Self::ConsultarPolitica => "consultar_politica",
            Self::ConsultarStock => "consultar_stock",
            Self::CrearDevolucion => "crear_devolucion",
            Self::CambiarTalla => "cambiar_talla",
            Self::ReenviarPedido => "reenviar_pedido",
            Self::CambiarDireccion => "cambiar_direccion",
            Self::EmitirReembolso => "emitir_reembolso",
            Self::EscalarAPersona => "escalar_a_persona",
            Self::ResponderCliente => "responder_cliente",
            Self::CerrarCaso => "cerrar_caso",
        }
    }

    pub fn zona(self) -> &'static str {
        match self {
            Self::ConsultarPedido => "archivo",
            Self::ConsultarPolitica => "politicas",
            Self::ConsultarStock | Self::CrearDevolucion | Self::CambiarTalla => "almacen",
            Self::ReenviarPedido | Self::CambiarDireccion => "envios",
            Self::EmitirReembolso => "caja",
            Self::EscalarAPersona => "aprobaciones",
            Self::ResponderCliente => "correo",
            Self::CerrarCaso => "campana",
        }
    }

    /// Las que sólo leen: se permiten incluso con el caso ya cerrado o escalado.
    pub fn es_consulta(self) -> bool {
        matches!(
            self,
            Self::ConsultarPedido | Self::ConsultarPolitica | Self::ConsultarStock
        )
    }

    fn descripcion(self) -> &'static str {
        match self {
            Self::ConsultarPedido => {
                "Datos del pedido del caso: líneas, pagos, envíos, devoluciones y reembolsos."
            }
            Self::ConsultarPolitica => "Texto de una política de la tienda.",
            Self::ConsultarStock => "Tallas y unidades disponibles de un producto.",
            Self::CrearDevolucion => {
                "Registra la devolución de una prenda del pedido. «defecto» sólo si llegó rota o mal."
            }
            Self::CambiarTalla => "Cambia la talla de una prenda y reserva la unidad nueva.",
            Self::ReenviarPedido => "Reenvía un pedido perdido o parado desde hace 7 días o más.",
            Self::CambiarDireccion => {
                "Cambia la dirección de un pedido que aún está en preparación."
            }
            Self::EmitirReembolso => {
                "Devuelve dinero: sólo un cobro duplicado o una prenda ya registrada como defectuosa. Importe en céntimos."
            }
            Self::EscalarAPersona => {
                "Pasa el caso a una persona del equipo, con propuesta de reembolso si procede."
            }
            Self::ResponderCliente => "Envía la respuesta al cliente, en su idioma. Una sola vez.",
            Self::CerrarCaso => "Cierra el caso. Antes hay que haber respondido al cliente.",
        }
    }

    fn esquema(self) -> Value {
        let texto = json!({ "type": "string" });
        let pedido =
            json!({ "type": "string", "description": "Código del pedido, p. ej. CB-1001" });
        let propiedades = match self {
            Self::ConsultarPedido => json!({ "pedido": pedido }),
            Self::ConsultarPolitica => json!({ "tema": {
                "type": "string",
                "enum": ["devoluciones", "cambios", "envios", "reembolsos", "direcciones"]
            } }),
            Self::ConsultarStock => json!({ "producto": {
                "type": "string", "description": "Referencia sin talla, p. ej. CB-JER-01"
            } }),
            Self::CrearDevolucion => json!({
                "pedido": pedido,
                "sku": texto,
                "motivo": { "type": "string", "enum": ["talla", "gusto", "defecto"] },
                "detalle": { "type": "string", "description": "Qué dice el cliente, en una frase corta" }
            }),
            Self::CambiarTalla => json!({ "pedido": pedido, "sku": texto, "talla": texto }),
            Self::ReenviarPedido => json!({ "pedido": pedido, "motivo": texto }),
            Self::CambiarDireccion => json!({ "pedido": pedido, "direccion": texto }),
            Self::EmitirReembolso => json!({
                "pedido": pedido, "importe_centimos": { "type": "integer" }, "motivo": texto
            }),
            Self::EscalarAPersona => json!({
                "motivo": texto,
                "propuesta": {
                    "type": ["object", "null"],
                    "properties": {
                        "accion": { "type": "string", "enum": ["reembolso"] },
                        "importe_centimos": { "type": "integer" }
                    },
                    "required": ["accion", "importe_centimos"],
                    "additionalProperties": false
                }
            }),
            Self::ResponderCliente => json!({
                "mensaje": { "type": "string", "description": "Entre 20 y 1200 caracteres" },
                "idioma": { "type": "string", "description": "Código de dos letras" }
            }),
            Self::CerrarCaso => json!({
                "resultado": { "type": "string", "enum": ["resuelto", "denegado"] },
                "resumen": { "type": "string", "description": "Una frase en español para el equipo" }
            }),
        };
        let obligatorias: Vec<&String> = propiedades
            .as_object()
            .map(|o| o.keys().collect())
            .unwrap_or_default();
        json!({
            "type": "object",
            "properties": propiedades,
            "required": obligatorias,
            "additionalProperties": false
        })
    }
}

/// Lo que se declara como `dynamicTools` al abrir cada hilo.
pub fn especificaciones() -> Vec<Value> {
    TODAS
        .into_iter()
        .map(|h| {
            json!({
                "type": "function",
                "name": h.nombre(),
                "description": h.descripcion(),
                "inputSchema": h.esquema(),
            })
        })
        .collect()
}
