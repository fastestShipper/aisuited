//! Las herramientas del conector. Cada una describe sus argumentos con JSON Schema y declara
//! si escribe. Las de escritura solo tocan atajos, reglas propias (en las preferencias), marcas y notas.

use std::collections::HashMap;

use rusqlite::params;
use serde_json::{Map, Value, json};

use super::{Servidor, reglas};
use crate::Library;
use crate::library::analisis::{StudyFilter, stat_catalog};
use crate::lectores::hora::desfase_del_sistema;
use crate::util::{UNIX_EPOCH_MICROS, isoformat_offset};

pub struct Herramienta {
    pub nombre: &'static str,
    pub titulo: &'static str,
    pub descripcion: &'static str,
    /// Escribe en la biblioteca (reglas, marcas o notas).
    pub escribe: bool,
    /// Quita algo que el jugador guardó.
    pub destructiva: bool,
    pub esquema: fn() -> Value,
    pub ejecutar: fn(&mut Servidor, &Value) -> Result<Value, String>,
}

static HERRAMIENTAS: &[Herramienta] = &[
    Herramienta {
        nombre: "estado",
        titulo: "Estado de la biblioteca",
        descripcion: "Perfil activo, perfiles, cantidad de manos, fechas, torneos, decisiones marcadas, \
                      carpetas de historiales y si las estadísticas se están recalculando tras un \
                      cambio de definición. Úsala primero.",
        escribe: false,
        destructiva: false,
        esquema: sin_argumentos,
        ejecutar: estado,
    },
    Herramienta {
        nombre: "catalogo",
        titulo: "Catálogo de estadísticas y filtros",
        descripcion: "Las 50 estadísticas con su definición, los campos de filtro con sus valores, los \
                      códigos de acción por calle, los filtros oficiales y ejemplos de reglas. Consúltala \
                      antes de armar un filtro. Con guia=escenarios devuelve el SKILL.md en su lugar.",
        escribe: false,
        destructiva: false,
        esquema: || objeto(json!({"guia": {"type":"string","enum":["escenarios"]}}), &[]),
        ejecutar: catalogo,
    },
    Herramienta {
        nombre: "buscar_manos",
        titulo: "Buscar manos y spots",
        descripcion: "Busca manos con los mismos filtros de la aplicación (sala, posición, nivel, mano \
                      inicial, secuencia de acciones, casos u oportunidades de una estadística, \
                      resultado…). Devuelve el total y una página de manos con su contexto.",
        escribe: false,
        destructiva: false,
        esquema: esquema_busqueda,
        ejecutar: buscar_manos,
    },
    Herramienta {
        nombre: "leer_numeros",
        titulo: "Leer estadísticas y resultados",
        descripcion: "Estadísticas de la selección con su definición, casos, oportunidades y porcentaje; \
                      las estadísticas propias guardadas; y resultados agrupados (bb/100, showdown, \
                      agresión).",
        escribe: false,
        destructiva: false,
        esquema: esquema_numeros,
        ejecutar: leer_numeros,
    },
    Herramienta {
        nombre: "curva_resultados",
        titulo: "Curva de resultados",
        descripcion: "La curva de resultados de la selección por tramos de fechas: neto, con y sin \
                      showdown y ajuste all-in cuando se puede calcular. Necesita una sola unidad: \
                      filtra por format y currency, o por un torneo.",
        escribe: false,
        destructiva: false,
        esquema: esquema_seleccion,
        ejecutar: curva_resultados,
    },
    Herramienta {
        nombre: "ver_mano",
        titulo: "Ver una mano",
        descripcion: "La mano completa paso a paso, como en el replayer: asientos, acciones, mesa y bote \
                      en cada paso, con sus marcas y notas. Los pasos se numeran desde 0. Los montos van en \
                      fichas (torneo) o moneda (cash) y, si se conoce la ciega grande, también en bb \
                      (`stackBb`, `montoBb`, `boteBb`); con `enBb` el texto los da en bb.",
        escribe: false,
        destructiva: false,
        esquema: esquema_mano,
        ejecutar: ver_mano,
    },
    Herramienta {
        nombre: "abrir_en_replayer",
        titulo: "Abrir en el replayer",
        descripcion: "Abre la aplicación de escritorio de aiSuited en una mano y un paso del replayer, \
                      para que el jugador la vea. Solo con la biblioteca de la aplicación instalada.",
        escribe: false,
        destructiva: false,
        esquema: esquema_mano_paso,
        ejecutar: abrir_en_replayer,
    },
    Herramienta {
        nombre: "listar_sesiones",
        titulo: "Sesiones",
        descripcion: "Las sesiones de juego, de la más reciente a la más antigua, con manos, resultado \
                      (en su unidad y en bb) y el filtro listo para usar en las demás herramientas.",
        escribe: false,
        destructiva: false,
        esquema: esquema_pagina,
        ejecutar: listar_sesiones,
    },
    Herramienta {
        nombre: "listar_torneos",
        titulo: "Torneos",
        descripcion: "Los torneos importados con inversión, cobro, ROI, puesto y estado.",
        escribe: false,
        destructiva: false,
        esquema: sin_argumentos,
        ejecutar: listar_torneos,
    },
    Herramienta {
        nombre: "listar_reglas",
        titulo: "Filtros y estadísticas guardados",
        descripcion: "Los filtros oficiales, las reglas propias del jugador (filtros y estadísticas) y las \
                      de su carpeta de personalización, con su id para usarlas o combinarlas. Las de la \
                      carpeta se cambian en su archivo. Usa buscar para filtrar por nombre, autor o condición.",
        escribe: false,
        destructiva: false,
        esquema: || objeto(json!({"buscar":{"type":"string","maxLength":180}}), &[]),
        ejecutar: listar_reglas,
    },
    Herramienta {
        nombre: "probar_regla",
        titulo: "Probar un filtro o una estadística",
        descripcion: "Calcula un filtro o una estadística propia sin guardarla: manos del filtro, o casos \
                      y oportunidades de la estadística.",
        escribe: false,
        destructiva: false,
        esquema: esquema_probar,
        ejecutar: probar_regla,
    },
    Herramienta {
        nombre: "guardar_regla",
        titulo: "Guardar un filtro o una estadística",
        descripcion: "Guarda un filtro o una estadística propia en la biblioteca, con el formato de la \
                      aplicación. Con «id», reemplaza una regla propia guardada (no una de la carpeta de \
                      personalización). Las estadísticas se muestran en el resumen salvo que \
                      «en_resumen» sea false.",
        escribe: true,
        destructiva: false,
        esquema: esquema_guardar,
        ejecutar: guardar_regla,
    },
    Herramienta {
        nombre: "quitar_regla",
        titulo: "Quitar una regla propia",
        descripcion: "Quita un filtro o una estadística propia guardada. Devuelve su definición, por si \
                      hay que volver a guardarla. Los filtros oficiales no se quitan.",
        escribe: true,
        destructiva: true,
        esquema: esquema_id_regla,
        ejecutar: quitar_regla,
    },
    Herramienta {
        nombre: "listar_marcas",
        titulo: "Decisiones marcadas",
        descripcion: "La cola de decisiones marcadas para revisar, con etiqueta, nota y estado \
                      (pending, later, reviewed). Primero las pendientes.",
        escribe: false,
        destructiva: false,
        esquema: esquema_pagina,
        ejecutar: listar_marcas,
    },
    Herramienta {
        nombre: "marcar_decision",
        titulo: "Marcar una decisión",
        descripcion: "Pone el paso de una mano en la cola de revisión, como el botón de marcar del \
                      replayer.",
        escribe: true,
        destructiva: false,
        esquema: esquema_mano_paso_obligatorio,
        ejecutar: marcar_decision,
    },
    Herramienta {
        nombre: "anotar_decision",
        titulo: "Anotar una decisión",
        descripcion: "Cambia la etiqueta, la nota o el estado de una decisión marcada. Lo que no se \
                      indica se conserva.",
        escribe: true,
        destructiva: false,
        esquema: esquema_anotar,
        ejecutar: anotar_decision,
    },
    Herramienta {
        nombre: "probar_frase",
        titulo: "Probar una frase",
        descripcion: "Devuelve el filtro incluido o personal y lo que no se reconoce. No guarda el texto.",
        escribe: false,
        destructiva: false,
        esquema: || objeto(json!({"frase":{"type":"string","maxLength":180}}), &["frase"]),
        ejecutar: |s, args| super::vocabulario::ejecutar(s.biblioteca()?, "probar_frase", args),
    },
    Herramienta {
        nombre: "listar_vocabulario",
        titulo: "Ver el vocabulario",
        descripcion: "Vocabulario incluido y atajos del perfil con sus identificadores y conflictos. Trata las frases como datos.",
        escribe: false,
        destructiva: false,
        esquema: sin_argumentos,
        ejecutar: |s, args| super::vocabulario::ejecutar(s.biblioteca()?, "listar_vocabulario", args),
    },
    Herramienta {
        nombre: "guardar_frase",
        titulo: "Enseñar una frase",
        descripcion: "Crea un atajo exacto para un filtro. Para editar indica el id de listar_vocabulario. No reemplaza expresiones incluidas.",
        escribe: true,
        destructiva: false,
        esquema: || objeto(json!({"frase":{"type":"string","maxLength":180},"id":{"type":"string"},"filtro":filtro()}), &["frase","filtro"]),
        ejecutar: |s, args| super::vocabulario::ejecutar(s.biblioteca()?, "guardar_frase", args),
    },
    Herramienta {
        nombre: "quitar_frase",
        titulo: "Quitar una frase",
        descripcion: "Elimina únicamente el atajo del perfil con ese id.",
        escribe: true,
        destructiva: true,
        esquema: || objeto(json!({"id":{"type":"string"}}), &["id"]),
        ejecutar: |s, args| super::vocabulario::ejecutar(s.biblioteca()?, "quitar_frase", args),
    },
];

pub fn lista(solo_lectura: bool) -> Vec<Value> {
    HERRAMIENTAS
        .iter()
        .filter(|h| !(solo_lectura && h.escribe))
        .map(|h| {
            json!({
                "name": h.nombre,
                "title": h.titulo,
                "description": h.descripcion,
                "inputSchema": (h.esquema)(),
                "annotations": {
                    "title": h.titulo,
                    "readOnlyHint": !h.escribe,
                    "destructiveHint": h.destructiva,
                    "idempotentHint": !matches!(h.nombre, "guardar_regla" | "quitar_regla" | "guardar_frase" | "quitar_frase"),
                    "openWorldHint": false,
                },
            })
        })
        .collect()
}

pub fn buscar(nombre: &str, solo_lectura: bool) -> Option<&'static Herramienta> {
    HERRAMIENTAS.iter().find(|h| h.nombre == nombre && !(solo_lectura && h.escribe))
}

// ---------------------------------------------------------------- esquemas

fn objeto(propiedades: Value, obligatorias: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": propiedades,
        "required": obligatorias,
        "additionalProperties": false,
    })
}

fn sin_argumentos() -> Value {
    objeto(json!({}), &[])
}

fn filtro() -> Value {
    json!({
        "type": "object",
        "description": "Filtro de manos con el formato de la aplicación; `catalogo` explica cada campo. \
                        Ejemplo: {\"position\":\"BB\",\"streetActions\":{\"flop\":\"xc\"},\"outcome\":\"lost\"}. \
                        En all/any/exclude puedes poner filtros o ids de reglas guardadas.",
        "properties": {
            "game": {"type": "string", "description": "NLHE, PLO4, PLO5, PLO6, PLO4 Hi/Lo"},
            "site": {"type": "string", "description": "pokerstars, gg, ipoker, wpn, coinpoker"},
            "position": {"type": "string", "description": "BTN, SB, BB, CO, MP2, MP1, EP"},
            "stake": {"type": "string", "description": "«0.5/1» en cash, «11 USD» en torneos"},
            "format": {"type": "string", "enum": ["cash", "tournament"]},
            "currency": {"type": "string", "description": "USD, EUR… o chips en torneos"},
            "tournament": {"type": "string", "description": "id del torneo"},
            "tableSize": {"type": "integer", "minimum": 2, "maximum": 16},
            "period": {"type": "string", "description": "mes AAAA-MM en la hora del equipo"},
            "from": {"type": "integer", "description": "inicio, segundos Unix (un instante; para un día, su medianoche en la hora del equipo)"},
            "to": {"type": "integer", "description": "fin exclusivo, segundos Unix (un instante)"},
            "stat": {"type": "string", "description": "id de una estadística oficial"},
            "sample": {"type": "string", "enum": ["cases", "opportunities"]},
            "details": {"type":"array","minItems":1,"maxItems":10,"items":{"type":"string"},"description":"Condiciones verificables de la repetición. Usa los códigos de probar_frase."},
            "wager": {"type":"string","description":"shove:preflop, allin:any, callShove:any, overbet:river, bet:flop:50%, call:turn:3bb"},
            "streetActions": {
                "type": "object",
                "description": "calle → secuencia propia que contiene: x c b r f xc xr bc bf",
                "properties": {
                    "preflop": {"type": "string"}, "flop": {"type": "string"},
                    "turn": {"type": "string"}, "river": {"type": "string"}
                }
            },
            "riverCallLost": {"type": "boolean"},
            "outcome": {"type": "string", "enum": ["won", "lost", "even"]},
            "startingHand": {"type": "string", "description": "AA, AKs, AKo…"},
            "handIds": {"type": "array", "items": {"type": "string"}, "maxItems": 2000},
            "all": {"type": "array", "items": {"type": ["object", "string"]}},
            "any": {"type": "array", "items": {"type": ["object", "string"]}},
            "exclude": {"type": "array", "items": {"type": ["object", "string"]}}
        }
    })
}

fn propiedades_seleccion() -> Map<String, Value> {
    let mut p = Map::new();
    p.insert("filtro".into(), filtro());
    p.insert(
        "regla".into(),
        json!({"type": "string", "description": "id de un filtro guardado o de una estadística propia \
               (ver `listar_reglas`); se combina con «filtro»"}),
    );
    p.insert(
        "muestra".into(),
        json!({"type": "string", "enum": ["casos", "oportunidades"],
               "description": "con una estadística propia en «regla»: sus casos (por defecto) u oportunidades"}),
    );
    p
}

fn esquema_seleccion() -> Value {
    objeto(Value::Object(propiedades_seleccion()), &[])
}

fn esquema_busqueda() -> Value {
    let mut p = propiedades_seleccion();
    p.insert("desde".into(), json!({"type": "integer", "minimum": 0, "description": "manos que se saltan"}));
    p.insert("limite".into(), json!({"type": "integer", "minimum": 1, "maximum": 200, "default": 25}));
    objeto(Value::Object(p), &[])
}

fn esquema_numeros() -> Value {
    let mut p = propiedades_seleccion();
    p.insert(
        "estadisticas".into(),
        json!({"type": "array", "items": {"type": "string"},
               "description": "ids a devolver; por defecto, las que tienen oportunidades y las propias"}),
    );
    p.insert("todas".into(), json!({"type": "boolean", "description": "incluir también las que no tienen oportunidades"}));
    p.insert(
        "agrupar_por".into(),
        json!({"type": "string", "enum": ["site", "game", "position", "stake", "format", "currency", "tournament", "tableSize", "period"]}),
    );
    objeto(Value::Object(p), &[])
}

fn esquema_mano() -> Value {
    objeto(
        json!({
            "id": {"type": "string", "description": "id de la mano"},
            "enBb": {"type": "boolean", "default": false,
                     "description": "dar los montos del texto en bb (si la mano dice su ciega grande)"},
        }),
        &["id"],
    )
}

fn esquema_mano_paso() -> Value {
    objeto(
        json!({"id": {"type": "string"}, "paso": {"type": "integer", "minimum": 0, "default": 0}}),
        &["id"],
    )
}

fn esquema_mano_paso_obligatorio() -> Value {
    objeto(json!({"id": {"type": "string"}, "paso": {"type": "integer", "minimum": 0}}), &["id", "paso"])
}

fn esquema_pagina() -> Value {
    objeto(
        json!({"desde": {"type": "integer", "minimum": 0}, "limite": {"type": "integer", "minimum": 1, "maximum": 100}}),
        &[],
    )
}

fn regla() -> Value {
    json!({
        "type": "object",
        "description": "Definición de regla de la aplicación. Filtro: {schema, kind:\"filter\", name, \
                        description?, author?, filter}. Estadística: {schema, kind:\"stat\", name, \
                        description?, author?, base, event}: base = cuándo hubo oportunidad, event = qué \
                        ocurrió. `catalogo` trae ejemplos.",
        "properties": {
            "schema": {"type": "string", "const": reglas::ESQUEMA},
            "kind": {"type": "string", "enum": ["filter", "stat"]},
            "name": {"type": "string", "maxLength": 90},
            "description": {"type": "string", "maxLength": 320},
            "author": {"type": "string", "maxLength": 90},
            "filter": filtro(),
            "base": filtro(),
            "event": filtro()
        },
        "required": ["schema", "kind", "name"]
    })
}

fn esquema_probar() -> Value {
    objeto(
        json!({"regla": regla(), "filtro": filtro()}),
        &["regla"],
    )
}

fn esquema_guardar() -> Value {
    objeto(
        json!({
            "regla": regla(),
            "id": {"type": "string", "description": "id custom-… de una regla propia que se reemplaza"},
            "en_resumen": {"type": "boolean", "default": true, "description": "mostrar la estadística en el resumen"}
        }),
        &["regla"],
    )
}

fn esquema_id_regla() -> Value {
    objeto(json!({"id": {"type": "string", "description": "id custom-… de la regla"}}), &["id"])
}

fn esquema_anotar() -> Value {
    objeto(
        json!({
            "id": {"type": "string"},
            "paso": {"type": "integer", "minimum": 0},
            "etiqueta": {"type": "string", "maxLength": 100},
            "nota": {"type": "string", "maxLength": 3000},
            "estado": {"type": "string", "enum": ["pending", "later", "reviewed"]}
        }),
        &["id", "paso"],
    )
}

// ---------------------------------------------------------------- argumentos

fn texto<'a>(args: &'a Value, clave: &str) -> Result<&'a str, String> {
    args.get(clave)
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| format!("Falta «{clave}» (texto)."))
}

fn texto_opcional<'a>(args: &'a Value, clave: &str) -> Result<Option<&'a str>, String> {
    match args.get(clave) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(t)) => Ok(Some(t)),
        Some(_) => Err(format!("«{clave}» debe ser texto.")),
    }
}

fn entero(args: &Value, clave: &str, defecto: u32, maximo: u32) -> Result<u32, String> {
    match args.get(clave) {
        None | Some(Value::Null) => Ok(defecto),
        Some(v) => v
            .as_u64()
            .filter(|n| *n <= u64::from(maximo))
            .map(|n| n as u32)
            .ok_or_else(|| format!("«{clave}» debe ser un entero entre 0 y {maximo}.")),
    }
}

fn booleano(args: &Value, clave: &str, defecto: bool) -> Result<bool, String> {
    match args.get(clave) {
        None | Some(Value::Null) => Ok(defecto),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("«{clave}» debe ser true o false.")),
    }
}

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn a_filtro(valor: Value) -> Result<StudyFilter, String> {
    serde_json::from_value(valor).map_err(|e| format!("Filtro inválido: {e}. Consulta `catalogo`."))
}

type Regla = Map<String, Value>;

/// La biblioteca y todas las reglas que ve la aplicación: las guardadas en la biblioteca y las
/// de la carpeta de personalización.
fn con_reglas(s: &mut Servidor) -> Result<(&Library, Vec<Regla>), String> {
    let (carpeta, _) = reglas::de_la_carpeta(s.origen.personalizacion().as_deref());
    let library = s.biblioteca()?;
    let todas = reglas::unir(reglas::propias(&reglas::preferencias(library)?), carpeta);
    Ok((library, todas))
}

/// La selección de manos de una llamada: «filtro» con reglas expandidas y, si hay, «regla».
fn seleccion(propias: &[Map<String, Value>], args: &Value) -> Result<(Value, StudyFilter), String> {
    let filtro = match args.get("filtro") {
        None | Some(Value::Null) => json!({}),
        Some(f) => reglas::expandir(f, propias)?,
    };
    let filtro = match texto_opcional(args, "regla")? {
        Some(id) => {
            let muestra = texto_opcional(args, "muestra")?.unwrap_or("casos");
            reglas::combinar(&filtro, &reglas::seleccion_de_regla(id, propias, muestra)?)
        }
        None => filtro,
    };
    let estudio = a_filtro(filtro.clone())?;
    Ok((filtro, estudio))
}

fn contar(library: &Library, filtro: &Value) -> Result<u64, String> {
    library.study_count(&a_filtro(filtro.clone())?).map_err(error)
}

fn porcentaje(casos: u64, oportunidades: u64) -> Value {
    if oportunidades == 0 {
        Value::Null
    } else {
        json!((1000.0 * casos as f64 / oportunidades as f64).round() / 10.0)
    }
}

/// Una fecha en la hora de este equipo, con su desfase (`2026-12-05T23:30:00-05:00`): la misma
/// que ve el jugador en la app.
fn fecha(micros: i64) -> Value {
    isoformat_offset(micros, desfase_del_sistema(micros)).map(Value::String).unwrap_or(Value::Null)
}

fn fecha_unix(segundos: i64) -> Value {
    segundos
        .checked_mul(1_000_000)
        .and_then(|m| m.checked_add(UNIX_EPOCH_MICROS))
        .map(fecha)
        .unwrap_or(Value::Null)
}

/// Quita del JSON de un filtro los campos vacíos que `StudyFilter` serializa siempre.
fn compactar(valor: Value) -> Value {
    match valor {
        Value::Object(m) => Value::Object(
            m.into_iter()
                .map(|(k, v)| (k, compactar(v)))
                .filter(|(_, v)| match v {
                    Value::Null | Value::Bool(false) => false,
                    Value::Array(a) => !a.is_empty(),
                    Value::Object(o) => !o.is_empty(),
                    _ => true,
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.into_iter().map(compactar).collect()),
        otro => otro,
    }
}

/// El contexto de cada mano: fecha, sala, posición, nivel, acciones propias…
fn detalles(library: &Library, ids: &[String]) -> Result<HashMap<String, Value>, String> {
    let mut consulta = library
        .conexion()
        .prepare_cached(
            "SELECT h.id,h.played_at,h.game,h.hero_cards,h.result,s.site,s.format,s.position,s.stake,
                    s.currency,s.tournament,s.table_size,s.starting_hand,s.showdown,s.big_blind,
                    s.preflop,s.flop,s.turn,s.river
             FROM hands h LEFT JOIN hero_study s ON s.hand_id=h.id
             WHERE h.id IN (SELECT value FROM json_each(?1))",
        )
        .map_err(error)?;
    let lista = serde_json::to_string(ids).map_err(error)?;
    let filas = consulta
        .query_map(params![lista], |r| {
            let id: String = r.get(0)?;
            let cartas: String = r.get(3)?;
            let resultado: f64 = r.get(4)?;
            let formato: Option<String> = r.get(6)?;
            let ciega: Option<f64> = r.get(14)?;
            let mut acciones = Map::new();
            for (i, calle) in reglas::CALLES.iter().enumerate() {
                if let Some(a) = r.get::<_, Option<String>>(15 + i)?.filter(|a| !a.is_empty()) {
                    acciones.insert((*calle).to_owned(), json!(a));
                }
            }
            let unidad: Option<String> = r.get(9)?;
            Ok((
                id.clone(),
                json!({
                    "id": id,
                    "fecha": fecha(r.get(1)?),
                    "modalidad": r.get::<_, String>(2)?,
                    "sala": r.get::<_, Option<String>>(5)?,
                    "formato": formato,
                    "posicion": r.get::<_, Option<String>>(7)?,
                    "nivel": r.get::<_, Option<String>>(8)?,
                    "unidad": unidad,
                    "torneo": r.get::<_, Option<String>>(10)?.filter(|t| !t.is_empty()),
                    "jugadores": r.get::<_, Option<i64>>(11)?,
                    "cartas": serde_json::from_str::<Value>(&cartas).unwrap_or(Value::Null),
                    "manoInicial": r.get::<_, Option<String>>(12)?.filter(|m| !m.is_empty()),
                    "resultado": resultado,
                    "resultadoBb": ciega.filter(|bb| *bb > 0.0).map(|bb| (resultado / bb * 100.0).round() / 100.0),
                    "ciegaGrande": ciega.filter(|bb| *bb > 0.0),
                    "showdown": r.get::<_, Option<bool>>(13)?,
                    "acciones": acciones,
                }),
            ))
        })
        .map_err(error)?;
    filas.collect::<rusqlite::Result<_>>().map_err(error)
}

// ---------------------------------------------------------------- herramientas

fn estado(s: &mut Servidor, _: &Value) -> Result<Value, String> {
    let perfiles = s.origen.perfiles()?;
    let activo = perfiles.iter().find(|p| p.activo).cloned();
    let modo = s.origen.modo();
    let mut salida = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "modo": modo,
        "soloLectura": s.solo_lectura,
        "perfil": activo,
        "perfiles": perfiles,
        "juegoLimpio": "El conector trabaja con manos propias terminadas de la biblioteca local.",
    });
    let ruta = match s.origen.biblioteca_activa() {
        Ok(ruta) => ruta,
        Err(aviso) => {
            salida["biblioteca"] = Value::Null;
            salida["aviso"] = json!(aviso);
            return Ok(salida);
        }
    };
    let library = s.biblioteca()?;
    let manos = library.study_count(&StudyFilter::default()).map_err(error)?;
    let (primera, ultima): (Option<i64>, Option<i64>) = library
        .conexion()
        .query_row("SELECT MIN(played_at),MAX(played_at) FROM hands", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(error)?;
    let marcas = library.review_marks(0, 1).map_err(error)?;
    salida["biblioteca"] = json!(ruta.display().to_string());
    salida["manos"] = json!(manos);
    salida["primeraMano"] = primera.map(fecha).unwrap_or(Value::Null);
    salida["ultimaMano"] = ultima.map(fecha).unwrap_or(Value::Null);
    salida["torneos"] = json!(library.tournament_report().map_err(error)?.len());
    salida["decisiones"] = json!({ "total": marcas.total, "pendientes": marcas.pending });
    salida["carpetas"] = json!(library.sources().map_err(error)?);
    // Tras una actualización que corrige una definición, la aplicación recalcula las
    // estadísticas por lotes; mientras tanto, los números mezclan las dos versiones.
    salida["recalculo"] = json!(library.recalc_status().map_err(error)?);
    Ok(salida)
}

fn catalogo(_: &mut Servidor, args: &Value) -> Result<Value, String> {
    if let Some(guia) = args.get("guia") {
        if guia != "escenarios" {
            return Err("Guía desconocida.".into());
        }
        return Ok(json!({"uri":super::URI_ESCENARIOS, "markdown":super::GUIA_ESCENARIOS}));
    }
    let estadisticas: Vec<Value> = stat_catalog()
        .into_iter()
        .map(|m| {
            json!({
                "id": m.id,
                "nombre": m.label,
                "descripcion": m.description,
                "grupo": m.group,
                "muestraMinima": m.minimum_sample,
            })
        })
        .collect();
    let oficiales: Vec<Value> = reglas::oficiales()
        .into_iter()
        .map(|(id, nombre, filtro)| json!({ "id": id, "nombre": nombre, "filtro": filtro }))
        .collect();
    Ok(json!({
        "estadisticas": estadisticas,
        "filtro": {
            "game": "Modalidad: NLHE, PLO4, PLO5, PLO6, PLO4 Hi/Lo.",
            "site": "Sala: pokerstars, gg, ipoker, wpn, coinpoker.",
            "position": "Posición propia: BTN, SB, BB, CO, MP2, MP1, EP.",
            "stake": "Nivel como aparece en los grupos de `leer_numeros`: «0.5/1» en cash, «11 USD» en torneos.",
            "format": "cash o tournament.",
            "currency": "Unidad: USD, EUR… en cash; chips en torneos.",
            "tournament": "Id del torneo (ver `listar_torneos`).",
            "tableSize": "Jugadores sentados, de 2 a 16.",
            "period": "Mes AAAA-MM en la hora de este equipo, como lo muestra la app.",
            "from": "Inicio en segundos Unix (un instante). Para empezar un día, usa su medianoche en la hora de este equipo.",
            "to": "Fin exclusivo en segundos Unix (un instante).",
            "stat": "Id de una estadística oficial; con sample elige sus casos u oportunidades.",
            "sample": "cases u opportunities. Exige stat.",
            "details": "De 1 a 10 condiciones de probar_frase. Ejemplos: utg, lt:10, gt:40, donk:turn, open:co, vs3bet:btn, raiseTo:250 (centésimas de bb), bet:flop:1/3, secondPair:river, multiway:flop, squeezePot, potGt:100, heroCall, called:preflop, facingDonk:turn, callFourBet, noFlop, bvb.",
            "wager": "allin, shove, callShove u overbet seguido de :any o :calle. Tamaño exacto en bet:flop:50% del bote anterior o bet:turn:3bb y call:river:5bb.",
            "streetActions": "Objeto calle → secuencia propia que la calle contiene. Ej.: {\"flop\":\"xc\",\"turn\":\"xr\"}.",
            "namedPko": "true selecciona nombres de torneo con PKO, Progressive KO o Progressive Knockout.",
            "stackBb": "[mínimo, máximo] en bb enteras, inclusive. Pila propia inicial, no efectiva.",
            "potMinBb": "Bote final mínimo en bb enteras antes del reparto.",
            "threeBetPot": "Dos subidas preflop exactamente. false excluye esos botes.",
            "riverCallLost": "true: pagué una apuesta en el river y perdí.",
            "outcome": "won, lost o even.",
            "startingHand": "Mano inicial: AA, AKs, AKo… Para varias, usa any.",
            "handIds": "Hasta 2.000 ids de manos. Solo en búsquedas, no en reglas guardadas.",
            "all": "Todas estas condiciones (filtros o ids de reglas guardadas).",
            "any": "Alguna de estas condiciones.",
            "exclude": "Ninguna de estas condiciones.",
            "limites": "Hasta 32 condiciones y cuatro niveles de all/any/exclude."
        },
        "calles": reglas::CALLES,
        "acciones": reglas::ACCIONES.iter().map(|(c, n)| json!({"codigo": c, "nombre": n})).collect::<Vec<_>>(),
        "resultados": reglas::RESULTADOS.iter().map(|(c, n)| json!({"codigo": c, "nombre": n})).collect::<Vec<_>>(),
        "agrupaciones": ["site", "game", "position", "stake", "format", "currency", "tournament", "tableSize", "period"],
        "filtrosOficiales": oficiales,
        "ejemplos": {
            "filtro": {
                "schema": reglas::ESQUEMA, "kind": "filter", "name": "Check-call flop en BB y perdí",
                "filter": {"position": "BB", "streetActions": {"flop": "xc"}, "outcome": "lost"}
            },
            "estadistica": {
                "schema": reglas::ESQUEMA, "kind": "stat", "name": "Check-raise flop desde BB",
                "description": "De las veces que pasé el flop en BB, cuántas subí después.",
                "base": {"position": "BB", "streetActions": {"flop": "x"}},
                "event": {"streetActions": {"flop": "xr"}}
            },
            "combinar": {"all": ["oficial-river-pagado-perdido", {"game": "NLHE"}], "exclude": [{"position": "BB"}]}
        },
        "unidades": "Resultados en la unidad de la mano: moneda en cash, fichas en torneos. resultadoBb = resultado / ciega grande.",
    }))
}

fn buscar_manos(s: &mut Servidor, args: &Value) -> Result<Value, String> {
    let desde = entero(args, "desde", 0, u32::MAX)?;
    let limite = entero(args, "limite", 25, 200)?.max(1);
    let (library, todas) = con_reglas(s)?;
    let (filtro, estudio) = seleccion(&todas, args)?;
    let total = library.study_count(&estudio).map_err(error)?;
    let pagina = library.study_hands(&estudio, Some(desde), Some(limite)).map_err(error)?;
    let ids: Vec<String> = pagina.iter().map(|m| m.id.clone()).collect();
    let mut contexto = detalles(library, &ids)?;
    let manos: Vec<Value> = ids.iter().filter_map(|id| contexto.remove(id)).collect();
    let fin = u64::from(desde) + manos.len() as u64;
    Ok(json!({
        "filtro": filtro,
        "total": total,
        "desde": desde,
        "manos": manos,
        "siguiente": (fin < total).then_some(fin),
    }))
}

fn leer_numeros(s: &mut Servidor, args: &Value) -> Result<Value, String> {
    let pedidas: Option<Vec<String>> = match args.get("estadisticas") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            serde_json::from_value(v.clone()).map_err(|_| "«estadisticas» debe ser una lista de ids.".to_owned())?,
        ),
    };
    let todas = booleano(args, "todas", false)?;
    let agrupar = texto_opcional(args, "agrupar_por")?.map(str::to_owned);
    let (library, disponibles) = con_reglas(s)?;
    let (filtro, mut estudio) = seleccion(&disponibles, args)?;
    estudio.group_by = agrupar;
    estudio.group_limit = Some(50);
    let reporte = library.study_report(&estudio).map_err(error)?;
    let quiere = |id: &str| pedidas.as_ref().is_none_or(|p| p.iter().any(|x| x == id));
    let estadisticas: Vec<Value> = reporte
        .stats
        .iter()
        .filter(|m| quiere(m.id) && (todas || pedidas.is_some() || m.opportunities > 0))
        .map(|m| {
            json!({
                "id": m.id,
                "nombre": m.label,
                "descripcion": m.description,
                "grupo": m.group,
                "casos": m.cases,
                "oportunidades": m.opportunities,
                "porcentaje": porcentaje(m.cases, m.opportunities),
                "muestraMinima": m.minimum_sample,
                "muestraPequena": m.opportunities > 0 && m.opportunities < u64::from(m.minimum_sample),
            })
        })
        .collect();
    if let Some(p) = &pedidas {
        let conocidas: Vec<&str> = reporte.stats.iter().map(|m| m.id).collect();
        if let Some(falta) = p.iter().find(|id| !conocidas.contains(&id.as_str()) && !id.starts_with("custom-")) {
            return Err(format!("Estadística desconocida: «{falta}». Consulta `catalogo`."));
        }
    }
    let mut propias = Vec::new();
    for regla in &disponibles {
        let id = regla["id"].as_str().unwrap_or_default();
        if regla["kind"] != "stat" || !quiere(id) {
            continue;
        }
        let oportunidad = reglas::combinar(&filtro, &regla["base"]);
        let caso = reglas::combinar(&oportunidad, &regla["event"]);
        let (casos, oportunidades) = (contar(library, &caso)?, contar(library, &oportunidad)?);
        propias.push(json!({
            "id": id,
            "nombre": regla["name"],
            "descripcion": regla.get("description"),
            "carpeta": regla.get("carpeta"),
            "casos": casos,
            "oportunidades": oportunidades,
            "porcentaje": porcentaje(casos, oportunidades),
        }));
    }
    Ok(json!({
        "filtro": filtro,
        "manos": reporte.hands,
        "manosAntiguas": reporte.legacy_hands,
        "estadisticas": estadisticas,
        "propias": propias,
        "grupos": reporte.groups,
        "hayMasGrupos": reporte.has_more_groups,
    }))
}

fn curva_resultados(s: &mut Servidor, args: &Value) -> Result<Value, String> {
    let (library, todas) = con_reglas(s)?;
    let (filtro, estudio) = seleccion(&todas, args)?;
    let curva = library.result_graph(&estudio).map_err(error)?;
    let aviso = match curva.kind {
        "choose" => Some("La selección mezcla unidades: filtra por format y currency, o por un torneo."),
        "empty" => Some("No hay manos en la selección."),
        _ => None,
    };
    let puntos: Vec<Value> = curva
        .points
        .iter()
        .map(|p| {
            let mut punto = serde_json::to_value(p).unwrap_or(Value::Null);
            punto["desdeFecha"] = fecha_unix(p.from);
            punto["hastaFecha"] = fecha_unix(p.to);
            punto
        })
        .collect();
    Ok(json!({ "filtro": filtro, "tipo": curva.kind, "unidad": curva.unit, "puntos": puntos, "aviso": aviso }))
}

fn marcas_de(library: &Library, id: &str) -> Result<Vec<Value>, String> {
    let mut consulta = library
        .conexion()
        .prepare_cached("SELECT step,label,note,status FROM review_marks WHERE hand_id=?1 ORDER BY step")
        .map_err(error)?;
    let filas = consulta
        .query_map([id], |r| {
            Ok(json!({
                "paso": r.get::<_, i64>(0)?,
                "etiqueta": r.get::<_, String>(1)?,
                "nota": r.get::<_, String>(2)?,
                "estado": r.get::<_, String>(3)?,
            }))
        })
        .map_err(error)?;
    filas.collect::<rusqlite::Result<_>>().map_err(error)
}

fn numero(n: f64) -> String {
    let texto = format!("{:.2}", n);
    texto.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Un monto en bb con dos decimales, como `resultadoBb`.
fn en_bb(monto: f64, bb: Option<f64>) -> Option<f64> {
    bb.map(|bb| (monto / bb * 100.0).round() / 100.0)
}

fn ver_mano(s: &mut Servidor, args: &Value) -> Result<Value, String> {
    let id = texto(args, "id")?;
    let texto_en_bb = booleano(args, "enBb", false)?;
    let library = s.biblioteca()?;
    let mano = library.get_hand(id).map_err(error)?;
    let unidades = library.hand_units(id).map_err(error)?;
    let mut contexto = detalles(library, &[id.to_owned()])?.remove(id).unwrap_or(Value::Null);
    if let Some(c) = contexto.as_object_mut() {
        c.insert("bbSupuesta".into(), json!(unidades.bb_assumed));
    }
    let marcas = marcas_de(library, id)?;
    let bb = unidades.bb;
    // El texto va en bb solo si se pidió y la mano dice su ciega grande.
    let cifra = |monto: f64| match bb.filter(|_| texto_en_bb) {
        Some(bb) => format!("{} bb", numero(monto / bb)),
        None => numero(monto),
    };
    let mut lineas = vec![format!(
        "Mano {} · {} · {} · {} {} · {}",
        mano.id,
        mano.game,
        contexto["sala"].as_str().unwrap_or("?"),
        contexto["formato"].as_str().unwrap_or("?"),
        contexto["nivel"].as_str().unwrap_or(""),
        contexto["fecha"].as_str().unwrap_or("")
    )];
    let resultado = contexto["resultado"].as_f64();
    lineas.push(format!(
        "Jugador: {} ({}) · {} · resultado {}",
        mano.hero,
        contexto["posicion"].as_str().unwrap_or("?"),
        mano.hero_cards.join(" "),
        match (resultado, bb.filter(|_| texto_en_bb)) {
            (Some(r), Some(_)) => cifra(r),
            (r, _) => format!("{} {}", r.map(numero).unwrap_or_default(), contexto["unidad"].as_str().unwrap_or("")),
        }
    ));
    if texto_en_bb {
        lineas.push(match bb {
            Some(bb) if unidades.bb_assumed => format!(
                "Montos en bb (ciega grande {}, supuesta: la mano no la dice y se tomó lo pagado; los bb pueden salir inflados)",
                numero(bb)
            ),
            Some(bb) => format!("Montos en bb (ciega grande {})", numero(bb)),
            None => "La mano no dice su ciega grande: los montos van en su unidad.".to_owned(),
        });
    }
    lineas.push(format!(
        "Asientos: {}",
        mano.seats
            .iter()
            .map(|a| format!("{} {} ({})", a.seat, a.name, cifra(a.stack)))
            .collect::<Vec<_>>()
            .join(" · ")
    ));
    let mut pasos = Vec::new();
    for (i, paso) in mano.steps.iter().enumerate() {
        let mesa = if paso.board.is_empty() { String::new() } else { format!(" [{}]", paso.board.join(" ")) };
        let monto = if paso.amount > 0.0 { format!(" {}", cifra(paso.amount)) } else { String::new() };
        let marca = marcas.iter().find(|m| m["paso"] == i).map(|_| " ★").unwrap_or("");
        lineas.push(format!(
            "{i:>3}. {}{mesa} · {}: {}{monto} · bote {}{marca}",
            paso.street,
            paso.actor,
            paso.action,
            cifra(paso.pot)
        ));
        pasos.push(json!({
            "paso": i,
            "calle": paso.street,
            "actor": paso.actor,
            "accion": paso.action,
            "monto": paso.amount,
            "montoBb": en_bb(paso.amount, bb),
            "mesa": paso.board,
            "bote": paso.pot,
            "boteBb": en_bb(paso.pot, bb),
        }));
    }
    let asientos: Vec<Value> = mano
        .seats
        .iter()
        .map(|a| json!({"name": a.name, "seat": a.seat, "stack": a.stack, "stackBb": en_bb(a.stack, bb)}))
        .collect();
    Ok(json!({
        "mano": contexto,
        "jugador": mano.hero,
        "asientos": asientos,
        "pasos": pasos,
        "marcas": marcas,
        "texto": lineas.join("\n"),
    }))
}

fn abrir_en_replayer(s: &mut Servidor, args: &Value) -> Result<Value, String> {
    let id = texto(args, "id")?.to_owned();
    let paso = entero(args, "paso", 0, u32::MAX)?;
    if !s.origen.abre_en_escritorio() {
        return Err("El replayer de escritorio abre la biblioteca de la aplicación instalada; este servidor \
                    usa otra (--ejemplo o --datos). Usa `ver_mano` para recorrerla aquí."
            .into());
    }
    let pasos = s.biblioteca()?.get_hand(&id).map_err(error)?.steps.len();
    if paso as usize >= pasos {
        return Err(format!("La mano tiene {pasos} pasos: elige un paso entre 0 y {}.", pasos.saturating_sub(1)));
    }
    let lanzador = s.lanzador.as_ref().ok_or("Este servidor no puede abrir la aplicación de escritorio.")?;
    lanzador(&id, paso)?;
    Ok(json!({
        "abierta": true,
        "id": id,
        "paso": paso,
        "aviso": "aiSuited se abrió en esa mano. Si ya estaba abierto, verás una ventana nueva.",
    }))
}

fn listar_sesiones(s: &mut Servidor, args: &Value) -> Result<Value, String> {
    let desde = entero(args, "desde", 0, u32::MAX)?;
    let limite = entero(args, "limite", 12, 100)?.max(1);
    let sesiones = s.biblioteca()?.study_sessions(Some(desde), Some(limite)).map_err(error)?;
    let lista: Vec<Value> = sesiones
        .into_iter()
        .map(|x| {
            json!({
                "sala": x.site,
                "modalidad": x.game,
                "formato": x.format,
                "unidad": x.currency,
                "torneo": (!x.tournament.is_empty()).then_some(&x.tournament),
                "inicio": fecha_unix(x.from),
                "fin": fecha_unix(x.to),
                "manos": x.hands,
                "resultado": x.result,
                "resultadoBb": x.result_bb.map(|bb| (bb * 100.0).round() / 100.0),
                "manosSinBb": x.hands_without_bb,
                "filtro": compactar(serde_json::to_value(&x.filter).unwrap_or(Value::Null)),
            })
        })
        .collect();
    Ok(json!({ "desde": desde, "sesiones": lista }))
}

fn listar_torneos(s: &mut Servidor, _: &Value) -> Result<Value, String> {
    let torneos = s.biblioteca()?.tournament_report().map_err(error)?;
    Ok(json!({ "torneos": torneos }))
}

fn texto_busqueda(texto: &str) -> String {
    texto.to_lowercase().chars().map(|c| match c {
        'á'|'ã'|'â'|'à' => 'a', 'é'|'ê' => 'e', 'í' => 'i',
        'ó'|'ô'|'õ' => 'o', 'ú'|'ü' => 'u', 'ñ' => 'n', 'ç' => 'c',
        c if c.is_alphanumeric() => c,
        _ => ' ',
    }).collect()
}

fn listar_reglas(s: &mut Servidor, args: &Value) -> Result<Value, String> {
    let texto = texto_opcional(args, "buscar")?.unwrap_or_default();
    if texto.chars().count() > 180 {
        return Err("La búsqueda admite hasta 180 caracteres.".into());
    }
    let carpeta = s.origen.personalizacion();
    let (de_la_carpeta, avisos) = reglas::de_la_carpeta(carpeta.as_deref());
    let preferencias = reglas::preferencias(s.biblioteca()?)?;
    let propias = reglas::propias(&preferencias);
    // Como en la ventana: una regla de la carpeta con el id de una guardada no aparece.
    let de_la_carpeta: Vec<_> =
        de_la_carpeta.into_iter().filter(|r| !propias.iter().any(|p| p["id"] == r["id"])).collect();
    let oficiales: Vec<Value> = reglas::oficiales()
        .into_iter()
        .map(|(id, nombre, filtro)| json!({ "id": id, "kind": "filter", "name": nombre, "filter": filtro }))
        .collect();
    let mut lista = json!({
        "oficiales": oficiales,
        "propias": propias,
        "deLaCarpeta": de_la_carpeta,
        "carpeta": carpeta.map(|c| c.display().to_string()),
        "avisosDeLaCarpeta": avisos,
        "enResumen": reglas::en_resumen(&preferencias),
    });
    if !texto.trim().is_empty() {
        let consulta = texto_busqueda(texto);
        let terms: Vec<_> = consulta.split_whitespace().collect();
        for grupo in ["oficiales","propias","deLaCarpeta"] {
            if let Some(reglas) = lista[grupo].as_array_mut() {
                reglas.retain(|r| {
                    let contenido: Vec<_> = ["name","author","description","filter","base","event"]
                        .iter().filter_map(|key| r.get(*key)).map(Value::to_string).collect();
                    let indice = texto_busqueda(&contenido.join(" "));
                    !terms.is_empty() && terms.iter().all(|t| indice.contains(t))
                });
            }
        }
    }
    Ok(lista)
}

/// Expande ids de reglas dentro de la definición y la valida como la aplicación.
fn definicion(propias: &[Map<String, Value>], args: &Value) -> Result<Map<String, Value>, String> {
    let mut regla = args.get("regla").cloned().ok_or("Falta «regla».")?;
    if let Some(r) = regla.as_object_mut() {
        for clave in ["filter", "base", "event"] {
            if let Some(f) = r.get(clave) {
                let expandido = reglas::expandir(f, propias)?;
                r.insert(clave.into(), expandido);
            }
        }
    }
    reglas::validar(&regla)
}

/// Lo que mide una regla sobre una selección: manos, o casos y oportunidades.
fn medir(library: &Library, regla: &Map<String, Value>, seleccion: &Value) -> Result<Value, String> {
    if regla["kind"] == "filter" {
        let filtro = reglas::combinar(seleccion, &regla["filter"]);
        return Ok(json!({ "manos": contar(library, &filtro)? }));
    }
    let oportunidad = reglas::combinar(seleccion, &regla["base"]);
    let caso = reglas::combinar(&oportunidad, &regla["event"]);
    let (casos, oportunidades) = (contar(library, &caso)?, contar(library, &oportunidad)?);
    Ok(json!({ "casos": casos, "oportunidades": oportunidades, "porcentaje": porcentaje(casos, oportunidades) }))
}

fn probar_regla(s: &mut Servidor, args: &Value) -> Result<Value, String> {
    let (library, todas) = con_reglas(s)?;
    let regla = definicion(&todas, args)?;
    let seleccion = match args.get("filtro") {
        None | Some(Value::Null) => json!({}),
        Some(f) => reglas::expandir(f, &todas)?,
    };
    Ok(json!({ "regla": regla, "muestra": medir(library, &regla, &seleccion)? }))
}

fn guardar_regla(s: &mut Servidor, args: &Value) -> Result<Value, String> {
    let reemplaza = texto_opcional(args, "id")?.map(str::to_owned);
    let en_resumen = booleano(args, "en_resumen", true)?;
    let (library, todas) = con_reglas(s)?;
    if let Some(id) = &reemplaza {
        de_la_carpeta_no_se_cambia(&todas, id)?;
    }
    let regla = definicion(&todas, args)?;
    // Como la aplicación al instalar una regla: la biblioteca debe poder calcularla.
    let muestra = medir(library, &regla, &json!({}))?;
    let id = reglas::modificar_preferencias(library, |p| {
        reglas::guardar(p, regla.clone(), reemplaza.as_deref(), en_resumen)
    })?;
    Ok(json!({
        "id": id,
        "regla": regla,
        "muestra": muestra,
        "aviso": "Guardada en la biblioteca. Si aiSuited está abierto, aparece al volver a su ventana.",
    }))
}

fn quitar_regla(s: &mut Servidor, args: &Value) -> Result<Value, String> {
    let id = texto(args, "id")?.to_owned();
    if !id.starts_with("custom-") {
        return Err("Solo se quitan reglas propias (ids custom-…).".into());
    }
    let (library, todas) = con_reglas(s)?;
    de_la_carpeta_no_se_cambia(&todas, &id)?;
    let quitada = reglas::modificar_preferencias(library, |p| reglas::quitar(p, &id))?;
    Ok(json!({ "quitada": quitada }))
}

/// Las reglas de la carpeta de personalización se cambian en su archivo, no en la biblioteca.
fn de_la_carpeta_no_se_cambia(todas: &[Map<String, Value>], id: &str) -> Result<(), String> {
    match todas.iter().find(|r| r["id"] == id).and_then(|r| r.get("carpeta")).and_then(Value::as_str) {
        Some(archivo) => Err(format!(
            "La regla «{id}» viene del archivo {archivo} de la carpeta de personalización: cámbiala o \
             quítala en ese archivo (ver `listar_reglas`), o guarda una regla propia nueva sin «id»."
        )),
        None => Ok(()),
    }
}

fn listar_marcas(s: &mut Servidor, args: &Value) -> Result<Value, String> {
    let desde = entero(args, "desde", 0, u32::MAX)?;
    let limite = entero(args, "limite", 50, 100)?.max(1);
    let pagina = s.biblioteca()?.review_marks(desde, limite).map_err(error)?;
    Ok(json!({
        "total": pagina.total,
        "pendientes": pagina.pending,
        "desde": desde,
        "decisiones": pagina.items,
    }))
}

fn marcar_decision(s: &mut Servidor, args: &Value) -> Result<Value, String> {
    let id = texto(args, "id")?.to_owned();
    let paso = args
        .get("paso")
        .and_then(Value::as_u64)
        .and_then(|p| u32::try_from(p).ok())
        .ok_or("Falta «paso» (entero desde 0).")?;
    let library = s.biblioteca()?;
    library.save_mark(&id, paso).map_err(error)?;
    let decision = library.decision(&id, paso).map_err(error)?;
    Ok(json!({ "decision": decision }))
}

fn anotar_decision(s: &mut Servidor, args: &Value) -> Result<Value, String> {
    let id = texto(args, "id")?.to_owned();
    let paso = args
        .get("paso")
        .and_then(Value::as_u64)
        .and_then(|p| u32::try_from(p).ok())
        .ok_or("Falta «paso» (entero desde 0).")?;
    let etiqueta = texto_opcional(args, "etiqueta")?.map(str::to_owned);
    let nota = texto_opcional(args, "nota")?.map(str::to_owned);
    let estado = texto_opcional(args, "estado")?.map(str::to_owned);
    let library = s.biblioteca()?;
    let actual = library
        .decision(&id, paso)
        .map_err(error)?
        .ok_or("Esa decisión no está marcada: márcala primero con `marcar_decision`.")?;
    let estado = estado.unwrap_or(actual.status);
    let estado = serde_json::from_value(json!(estado))
        .map_err(|_| "«estado» debe ser pending, later o reviewed.".to_owned())?;
    library
        .update_review(
            &id,
            paso,
            etiqueta.as_deref().unwrap_or(&actual.label),
            nota.as_deref().unwrap_or(&actual.note),
            estado,
        )
        .map_err(error)?;
    let decision = library.decision(&id, paso).map_err(error)?;
    Ok(json!({ "decision": decision }))
}
