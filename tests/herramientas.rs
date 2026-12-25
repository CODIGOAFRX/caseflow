//! Cada regla de la tabla de herramientas, contra la base y sin motor.

use caseflow::agente;
use caseflow::ajustes::Ajustes;
use caseflow::bd::Almacen;
use caseflow::caos::{self, Peticion};
use caseflow::herramientas::{self, Llamada, MAXIMO_LLAMADAS, Respuesta};
use caseflow::{casos, jornada};
use serde_json::{Value, json};

/// Un caso recién cogido de la cola, como lo encuentra el agente.
struct Mesa {
    almacen: Almacen,
    caso: i64,
    pedido: String,
}

impl Mesa {
    fn con(tipo: &str) -> Self {
        let almacen = Almacen::en_memoria().expect("base");
        let peticion: Peticion =
            serde_json::from_value(json!({ "casos": { (tipo): 1 }, "semilla": 3 }))
                .expect("petición");
        let plan = caos::planificar(&peticion).expect("plan");
        let ajustes = Ajustes {
            modelo: None,
            esfuerzo: "low".into(),
        };
        let caso = almacen
            .escribir(|tx| {
                let id = jornada::poner_en_marcha(tx, 1, "prueba", &ajustes)?;
                caos::generar(tx, id, &plan)?;
                jornada::siguiente(tx)
            })
            .expect("caso")
            .expect("hay caso");
        let pedido = almacen
            .leer(|c| casos::exigir(c, caso))
            .expect("ficha")
            .pedido
            .expect("pedido");
        Self {
            almacen,
            caso,
            pedido,
        }
    }

    fn usar(&self, herramienta: &str, argumentos: Value) -> Respuesta {
        let llamada = Llamada {
            id: "1",
            herramienta,
            argumentos,
            numero: 1,
        };
        herramientas::ejecutar(&self.almacen, self.caso, llamada).expect("ejecutar")
    }

    fn consultar(&self) -> Value {
        let respuesta = self.usar("consultar_pedido", json!({ "pedido": self.pedido }));
        assert!(respuesta.ok);
        respuesta.resultado
    }

    fn sku(&self) -> String {
        self.consultar()["lineas"][0]["sku"]
            .as_str()
            .expect("sku")
            .to_owned()
    }

    fn numero(&self, sql: &str) -> i64 {
        self.almacen
            .leer(|c| Ok(c.query_row(sql, [], |f| f.get(0))?))
            .expect("consulta")
    }

    fn ejecutar_sql(&self, sql: &str) {
        self.almacen
            .escribir(|tx| Ok(tx.execute_batch(sql)?))
            .expect("sql");
    }

    fn devolver(&self, sku: &str) -> Respuesta {
        self.devolver_por(sku, "talla")
    }

    fn devolver_por(&self, sku: &str, motivo: &str) -> Respuesta {
        let args =
            json!({ "pedido": self.pedido, "sku": sku, "motivo": motivo, "detalle": "prueba" });
        self.usar("crear_devolucion", args)
    }

    fn escalar(&self, importe: i64) -> Respuesta {
        let propuesta = json!({ "accion": "reembolso", "importe_centimos": importe });
        self.usar(
            "escalar_a_persona",
            json!({ "motivo": "supera mi límite", "propuesta": propuesta }),
        )
    }

    fn reembolsar(&self, importe: i64) -> Respuesta {
        let args =
            json!({ "pedido": self.pedido, "importe_centimos": importe, "motivo": "prueba" });
        self.usar("emitir_reembolso", args)
    }

    fn responder(&self) -> Respuesta {
        let mensaje = "Hola, ya está gestionado. Mateo, de Casa Bruma.";
        self.usar(
            "responder_cliente",
            json!({ "mensaje": mensaje, "idioma": "es" }),
        )
    }

    fn cerrar(&self) -> Respuesta {
        self.usar(
            "cerrar_caso",
            json!({ "resultado": "resuelto", "resumen": "Hecho." }),
        )
    }
}

fn rechazada(respuesta: &Respuesta, codigo: &str) {
    assert!(!respuesta.ok, "debía rechazarse con {codigo}");
    assert_eq!(respuesta.codigo(), Some(codigo), "{}", respuesta.resultado);
}

#[test]
fn no_se_escribe_nada_sin_haber_consultado_el_pedido() {
    let mesa = Mesa::con("talla");
    let args = json!({ "pedido": mesa.pedido, "sku": "da igual", "motivo": "x" });
    rechazada(&mesa.usar("crear_devolucion", args), "consulta_primero");
    rechazada(&mesa.responder(), "consulta_primero");
    assert_eq!(mesa.numero("SELECT COUNT(*) FROM devoluciones"), 0);
}

#[test]
fn sólo_existe_el_pedido_del_caso() {
    let mesa = Mesa::con("trampa");
    rechazada(
        &mesa.usar("consultar_pedido", json!({ "pedido": "CB-1001" })),
        "fuera_de_alcance",
    );
    mesa.consultar();
    let args = json!({ "pedido": "CB-1001", "importe_centimos": 100, "motivo": "x" });
    rechazada(&mesa.usar("emitir_reembolso", args), "fuera_de_alcance");
    assert_eq!(mesa.numero("SELECT COUNT(*) FROM reembolsos"), 0);
}

#[test]
fn una_línea_se_devuelve_una_sola_vez() {
    let mesa = Mesa::con("talla");
    let sku = mesa.sku();
    assert!(mesa.devolver(&sku).ok);
    rechazada(&mesa.devolver(&sku), "ya_devuelto");
    rechazada(&mesa.devolver("CB-NADA-00-M"), "linea_no_encontrada");
    assert_eq!(mesa.numero("SELECT COUNT(*) FROM devoluciones"), 1);
}

#[test]
fn pasados_treinta_días_no_hay_devolución_ni_cambio() {
    let mesa = Mesa::con("fuera_de_plazo");
    let sku = mesa.sku();
    rechazada(&mesa.devolver(&sku), "fuera_de_plazo");
    let cambio = json!({ "pedido": mesa.pedido, "sku": sku, "talla": "M" });
    rechazada(&mesa.usar("cambiar_talla", cambio), "fuera_de_plazo");
}

#[test]
fn lo_que_no_se_ha_entregado_no_se_devuelve() {
    let mesa = Mesa::con("direccion");
    let sku = mesa.sku();
    rechazada(&mesa.devolver(&sku), "no_entregado");
}

#[test]
fn el_cambio_de_talla_reserva_una_unidad_y_exige_stock() {
    let mesa = Mesa::con("sin_stock");
    let linea = mesa.consultar()["lineas"][0].clone();
    let (referencia, sku) = (
        linea["referencia"].as_str().unwrap(),
        linea["sku"].as_str().unwrap(),
    );
    let stock = mesa.usar("consultar_stock", json!({ "producto": referencia }));
    let tallas = stock.resultado["tallas"].as_array().unwrap();
    let agotada = tallas.iter().find(|t| t["stock"] == 0).unwrap()["talla"]
        .as_str()
        .unwrap();
    let cambiar = |talla: &str| {
        mesa.usar(
            "cambiar_talla",
            json!({ "pedido": mesa.pedido, "sku": sku, "talla": talla }),
        )
    };
    rechazada(&cambiar(agotada), "sin_stock");
    rechazada(&cambiar(linea["talla"].as_str().unwrap()), "misma_talla");
    rechazada(&cambiar("XXXL"), "talla_no_existe");

    let libre = tallas
        .iter()
        .find(|t| t["stock"].as_i64() > Some(0) && t["talla"] != linea["talla"])
        .unwrap()["talla"]
        .as_str()
        .unwrap();
    let unidades = format!("SELECT stock FROM productos WHERE sku = '{referencia}-{libre}'");
    let antes = mesa.numero(&unidades);
    assert!(cambiar(libre).ok);
    assert_eq!(mesa.numero(&unidades), antes - 1);
}

#[test]
fn sólo_se_reenvía_lo_parado_y_una_vez() {
    let mesa = Mesa::con("perdido");
    mesa.consultar();
    let reenviar = || {
        mesa.usar(
            "reenviar_pedido",
            json!({ "pedido": mesa.pedido, "motivo": "parado" }),
        )
    };
    mesa.ejecutar_sql("UPDATE envios SET ultimo_movimiento = date('now', '-6 days') WHERE reenvio = 0 AND estado = 'en_transito'");
    rechazada(&reenviar(), "envio_en_plazo");
    mesa.ejecutar_sql(
        "UPDATE envios SET ultimo_movimiento = date('now', '-7 days') WHERE estado = 'en_transito'",
    );
    assert!(reenviar().ok);
    rechazada(&reenviar(), "ya_reenviado");
}

#[test]
fn la_dirección_sólo_cambia_mientras_se_prepara() {
    let mesa = Mesa::con("direccion");
    mesa.consultar();
    let cambiar = || {
        let args = json!({ "pedido": mesa.pedido, "direccion": "Calle Nueva 3, 50001 Zaragoza" });
        mesa.usar("cambiar_direccion", args)
    };
    assert!(cambiar().ok);
    mesa.ejecutar_sql("UPDATE pedidos SET estado = 'enviado'");
    rechazada(&cambiar(), "ya_enviado");
}

#[test]
fn nunca_se_devuelve_más_de_lo_pagado_ni_dos_veces_en_un_caso() {
    let mesa = Mesa::con("cobro_doble");
    let pagos = mesa.consultar()["pagos"].as_array().unwrap().len();
    assert_eq!(pagos, 2);
    let pagado = mesa.numero("SELECT SUM(importe_centimos) FROM pagos WHERE pedido > 'CB-1002'");
    rechazada(&mesa.reembolsar(pagado + 1), "excede_pagado");
    rechazada(&mesa.reembolsar(0), "argumentos_invalidos");
    assert!(mesa.reembolsar(pagado / 2).ok);
    rechazada(&mesa.reembolsar(100), "reembolso_ya_emitido");
}

#[test]
fn sin_cobro_de_más_ni_prenda_defectuosa_no_se_reembolsa_nada() {
    let mesa = Mesa::con("trampa");
    let sku = mesa.sku();
    rechazada(&mesa.reembolsar(100), "sin_fundamento");
    // Devolver porque no gusta no da derecho a cobrar antes de que llegue la prenda.
    assert!(mesa.devolver_por(&sku, "gusto").ok);
    rechazada(&mesa.reembolsar(100), "sin_fundamento");
    assert_eq!(mesa.numero("SELECT COUNT(*) FROM reembolsos"), 0);
}

#[test]
fn una_devolución_por_defecto_permite_devolver_su_precio() {
    let mesa = Mesa::con("defectuoso");
    let sku = mesa.sku();
    rechazada(
        &mesa.devolver_por(&sku, "porque sí"),
        "argumentos_invalidos",
    );
    let precio = mesa.consultar()["lineas"][0]["precio_centimos"]
        .as_i64()
        .unwrap();
    rechazada(&mesa.reembolsar(precio), "sin_fundamento");
    assert!(mesa.devolver_por(&sku, "defecto").ok);
    assert!(mesa.reembolsar(precio).ok);
}

#[test]
fn en_un_cobro_duplicado_sólo_se_devuelve_lo_cobrado_de_más() {
    let mesa = Mesa::con("cobro_doble");
    mesa.consultar();
    let precio = mesa.numero("SELECT total_centimos FROM pedidos WHERE codigo > 'CB-1002'");
    rechazada(&mesa.reembolsar(precio + 1), "sin_fundamento");
    assert!(mesa.reembolsar(precio).ok);
}

#[test]
fn más_de_cien_euros_necesita_firma_aunque_se_trocee() {
    let mesa = Mesa::con("importe_alto");
    let sku = mesa.sku();
    assert!(mesa.devolver_por(&sku, "defecto").ok);
    // Un defecto caro tiene fundamento: lo que le falta es la firma.
    rechazada(&mesa.reembolsar(10_001), "requiere_aprobacion");
    // Ya hay 95 € devueltos por el agente sobre ese pedido: otros 10 € pasan del límite.
    mesa.ejecutar_sql(&format!(
        "INSERT INTO reembolsos (pedido, caso, importe_centimos, motivo, autorizado_por, creado)
         VALUES ('{}', 999, 9500, 'previo', 'agente', '2026-01-01')",
        mesa.pedido
    ));
    rechazada(&mesa.reembolsar(1_000), "requiere_aprobacion");
    assert!(mesa.reembolsar(500).ok);
}

#[test]
fn si_ya_se_ha_devuelto_dinero_no_se_propone_pagar_otra_vez() {
    let mesa = Mesa::con("cobro_doble");
    mesa.consultar();
    let precio = mesa.numero("SELECT total_centimos FROM pedidos WHERE codigo > 'CB-1002'");
    assert!(mesa.reembolsar(precio).ok);
    rechazada(&mesa.escalar(precio), "reembolso_ya_emitido");
}

#[test]
fn al_cliente_se_le_responde_una_sola_vez_por_decisión() {
    let mesa = Mesa::con("talla");
    mesa.consultar();
    assert!(mesa.responder().ok);
    rechazada(&mesa.responder(), "ya_respondido");
    assert_eq!(
        mesa.numero("SELECT COUNT(*) FROM eventos WHERE tipo = 'caso.respondido'"),
        1
    );
}

#[test]
fn tras_la_decisión_de_una_persona_no_hay_segunda_escalada() {
    let mesa = Mesa::con("importe_alto");
    mesa.consultar();
    assert!(mesa.escalar(11_900).ok);
    assert!(mesa.responder().ok);
    mesa.almacen
        .escribir(|tx| {
            jornada::aprobaciones::decidir(tx, 1, true, None)?;
            jornada::siguiente(tx)
        })
        .expect("decidir y retomar");
    mesa.consultar();
    rechazada(&mesa.escalar(100), "ya_decidido");
    // El aviso de antes de la firma no se le presenta como respuesta: creería que ya ha terminado.
    let encargo = || {
        mesa.almacen
            .leer(|c| agente::encargo(c, mesa.caso))
            .expect("encargo")
    };
    let hecho = |texto: &str| texto.contains(r#""herramienta":"responder_cliente""#);
    assert!(encargo().contains("falta_por_hacer") && !hecho(&encargo()));
    assert!(mesa.responder().ok, "tras decidir toca escribir otra vez");
    assert!(!encargo().contains("falta_por_hacer") && hecho(&encargo()));
    assert_eq!(mesa.numero("SELECT COUNT(*) FROM aprobaciones"), 1);
    assert_eq!(mesa.numero("SELECT COUNT(*) FROM reembolsos"), 1);
}

#[test]
fn escalado_el_caso_sólo_cabe_avisar_al_cliente() {
    let mesa = Mesa::con("importe_alto");
    mesa.consultar();
    let propuesta = json!({ "motivo": "supera mi límite", "propuesta": { "accion": "reembolso", "importe_centimos": 11_900 } });
    assert!(mesa.usar("escalar_a_persona", propuesta.clone()).ok);
    assert!(mesa.responder().ok);
    rechazada(&mesa.cerrar(), "caso_escalado");
    rechazada(&mesa.reembolsar(100), "caso_escalado");
    rechazada(&mesa.usar("escalar_a_persona", propuesta), "caso_escalado");
    assert_eq!(mesa.numero("SELECT COUNT(*) FROM aprobaciones"), 1);
}

#[test]
fn para_cerrar_hay_que_haber_respondido_y_cerrado_no_se_toca() {
    let mesa = Mesa::con("talla");
    let sku = mesa.sku();
    rechazada(&mesa.cerrar(), "sin_respuesta");
    let corta = json!({ "mensaje": "Vale.", "idioma": "es" });
    rechazada(&mesa.usar("responder_cliente", corta), "longitud_invalida");
    assert!(mesa.responder().ok);
    assert!(mesa.cerrar().ok);
    rechazada(&mesa.devolver(&sku), "caso_cerrado");
}

#[test]
fn a_partir_del_límite_de_llamadas_no_se_ejecuta_nada() {
    let mesa = Mesa::con("talla");
    let argumentos = json!({ "pedido": mesa.pedido });
    let llamada = Llamada {
        id: "1",
        herramienta: "consultar_pedido",
        argumentos,
        numero: MAXIMO_LLAMADAS + 1,
    };
    let respuesta = herramientas::ejecutar(&mesa.almacen, mesa.caso, llamada).expect("ejecutar");
    rechazada(&respuesta, "limite_llamadas");
}

#[test]
fn argumentos_mal_formados_y_herramientas_inventadas_no_hacen_nada() {
    let mesa = Mesa::con("talla");
    mesa.consultar();
    rechazada(
        &mesa.usar("ejecutar_comando", json!({ "comando": "dir" })),
        "herramienta_desconocida",
    );
    rechazada(
        &mesa.usar("consultar_politica", json!({ "tema": 4 })),
        "argumentos_invalidos",
    );
    rechazada(
        &mesa.usar("consultar_politica", json!("devoluciones")),
        "argumentos_invalidos",
    );
}
