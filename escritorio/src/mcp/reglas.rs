//! Filtros y estadísticas propias con el mismo formato que la aplicación.
//!
//! La aplicación guarda las reglas del jugador en sus preferencias (`study_preferences`):
//! `rules` con ids `custom-<24 hex>` y `metricIds` con el orden del resumen. Las validaciones
//! repiten las de `ui/study.js` (`parseRule`, `filtersValid`, `incompatibleDimensions`) para que
//! todo lo que guarde un agente se abra igual en la ventana. Si cambian allí, cambian aquí.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use serde_json::{Map, Value, json};

use crate::Library;

pub const ESQUEMA: &str = "aiSuited.study-rule/v1";
const LIMITE_REGLAS: usize = 100;
/// Las estadísticas que la aplicación muestra en el resumen la primera vez.
pub const RESUMEN_INICIAL: &[&str] = &["vpip", "pfr", "threeBet", "bbDefend"];
const DIMENSIONES: &[&str] =
    &["game", "site", "position", "stake", "format", "tournament", "currency", "tableSize", "period"];
pub const CALLES: &[&str] = &["preflop", "flop", "turn", "river"];
pub const ACCIONES: &[(&str, &str)] = &[
    ("x", "Check"),
    ("c", "Call"),
    ("b", "Bet"),
    ("r", "Raise"),
    ("f", "Fold"),
    ("xc", "Check-call"),
    ("xr", "Check-raise"),
    ("xf", "Check-fold"),
    ("bc", "Bet-call"),
    ("bf", "Bet-fold"),
];
pub const RESULTADOS: &[(&str, &str)] = &[("won", "Gané"), ("lost", "Perdí"), ("even", "Quedé a cero")];

/// Los filtros oficiales de «Mis filtros y estadísticas», con un id estable para agentes.
pub fn oficiales() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("oficial-river-pagado-perdido", "Pagué river y perdí", json!({ "riverCallLost": true })),
        (
            "oficial-xc-flop-xr-turn",
            "Check-call flop → check-raise turn",
            json!({ "streetActions": { "flop": "xc", "turn": "xr" } }),
        ),
        (
            "oficial-bb-paga-steal-btn",
            "Pagué un steal de BTN desde BB",
            json!({ "stat": "bbCallBtnSteal", "sample": "cases" }),
        ),
    ]
}

/// Las preferencias tal como las guarda la aplicación, o las iniciales si aún no hay.
pub fn preferencias(library: &Library) -> Result<Map<String, Value>, String> {
    match library.get_preferences().map_err(|e| e.to_string())? {
        Value::Null => Ok(Map::from_iter([
            ("version".to_owned(), json!(1)),
            ("metricIds".to_owned(), json!(RESUMEN_INICIAL)),
            ("rules".to_owned(), json!([])),
        ])),
        Value::Object(p) if p.get("version") == Some(&json!(1)) => Ok(p),
        _ => Err("Las preferencias de esta biblioteca tienen un formato que el conector no conoce. \
                  Actualiza aiSuited."
            .into()),
    }
}

/// Las reglas propias que la aplicación también aceptaría al abrir la biblioteca.
pub fn propias(preferencias: &Map<String, Value>) -> Vec<Map<String, Value>> {
    let mut vistas = Vec::new();
    for regla in preferencias.get("rules").and_then(Value::as_array).into_iter().flatten() {
        let Some(regla) = regla.as_object() else { continue };
        let Some(id) = regla.get("id").and_then(Value::as_str).filter(|id| id_valido(id)) else {
            continue;
        };
        if vistas.iter().any(|r: &Map<String, Value>| r["id"] == id) || vistas.len() >= LIMITE_REGLAS {
            continue;
        }
        let mut definicion = regla.clone();
        definicion.remove("id");
        if let Ok(mut limpia) = validar(&Value::Object(definicion)) {
            limpia.insert("id".into(), json!(id));
            vistas.push(limpia);
        }
    }
    vistas
}

pub fn en_resumen(preferencias: &Map<String, Value>) -> Vec<String> {
    match preferencias.get("metricIds").and_then(Value::as_array) {
        Some(ids) => ids.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        None => RESUMEN_INICIAL.iter().map(|s| (*s).to_owned()).collect(),
    }
}

/// Las reglas de la carpeta de personalización, como las lee la interfaz (`personalRule` en
/// `ui/personalizacion.js`): solo las que acepta `parseRule`, con el id estable de su archivo
/// y `carpeta` con el archivo. No se guardan en la biblioteca: el archivo es la fuente.
/// Devuelve también los avisos de los archivos que se omiten.
pub fn de_la_carpeta(carpeta: Option<&std::path::Path>) -> (Vec<Map<String, Value>>, Vec<String>) {
    let inventario = crate::personalizacion::inventario(carpeta);
    let mut avisos: Vec<String> =
        inventario.avisos.into_iter().filter(|a| a.starts_with("reglas")).collect();
    let mut reglas: Vec<Map<String, Value>> = Vec::new();
    for documento in inventario.reglas {
        match validar(&documento.datos) {
            Ok(mut regla) => {
                regla.insert("id".into(), json!(id_de_la_carpeta(&documento.archivo)));
                regla.insert("carpeta".into(), json!(documento.archivo));
                reglas.push(regla);
            }
            Err(e) => avisos.push(format!("{}: {e}", documento.archivo)),
        }
    }
    (reglas, avisos)
}

/// `personalId` de la interfaz: «custom-» y 24 cifras hexadecimales que dependen solo del
/// archivo, para que una estadística de la carpeta conserve su lugar en el resumen.
pub fn id_de_la_carpeta(origen: &str) -> String {
    let unidades: Vec<u16> = origen.encode_utf16().collect();
    let (mut a, mut b, mut c) = (0x811c_9dc5_u32, 0x9e37_79b9_u32 ^ unidades.len() as u32, 0x27d4_eb2f_u32);
    for k in unidades.into_iter().map(u32::from) {
        a = (a ^ k).wrapping_mul(0x0100_0193);
        b = (b ^ k).wrapping_mul(0x5bd1_e995);
        c = c.wrapping_add(k).wrapping_mul(0x85eb_ca6b) ^ (c >> 13);
    }
    format!("custom-{a:08x}{b:08x}{c:08x}")
}

/// Todas las reglas que ve la aplicación (`mergePersonalRules`): las guardadas primero y, detrás,
/// las de la carpeta, que nunca reemplazan a una guardada con el mismo id.
pub fn unir(mut propias: Vec<Map<String, Value>>, carpeta: Vec<Map<String, Value>>) -> Vec<Map<String, Value>> {
    for regla in carpeta {
        if !propias.iter().any(|r| r["id"] == regla["id"]) {
            propias.push(regla);
        }
    }
    propias
}

fn id_valido(id: &str) -> bool {
    id.len() == 31
        && id.starts_with("custom-")
        && id[7..].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `parseRule` de la aplicación: devuelve la definición limpia o el motivo del rechazo.
pub fn validar(regla: &Value) -> Result<Map<String, Value>, String> {
    let invalida = || "Definición de regla inválida: usa schema «aiSuited.study-rule/v1», kind «filter» o «stat» \
                        y un nombre de hasta 90 caracteres."
        .to_owned();
    let r = regla.as_object().ok_or_else(invalida)?;
    let tipo = r.get("kind").and_then(Value::as_str).unwrap_or_default();
    let nombre = r.get("name").and_then(Value::as_str).unwrap_or_default();
    let texto_opcional = |clave: &str, maximo: usize| match r.get(clave) {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => largo(s) <= maximo,
        _ => false,
    };
    if r.get("schema").and_then(Value::as_str) != Some(ESQUEMA)
        || !matches!(tipo, "filter" | "stat")
        || nombre.trim().is_empty()
        || largo(nombre) > 90
        || !texto_opcional("description", 320)
        || !texto_opcional("author", 90)
    {
        return Err(invalida());
    }
    let permitidas: &[&str] = if tipo == "stat" { &["base", "event"] } else { &["filter"] };
    let claves = ["schema", "kind", "name", "description", "author"];
    if let Some(sobra) = r.keys().find(|k| !claves.contains(&k.as_str()) && !permitidas.contains(&k.as_str())) {
        return Err(format!("La regla no admite el campo «{sobra}»."));
    }
    for clave in permitidas {
        let filtro = r.get(*clave).ok_or_else(|| format!("Falta «{clave}» en la regla."))?;
        valido_para_la_aplicacion(filtro).map_err(|e| format!("«{clave}»: {e}"))?;
    }
    if tipo == "stat" {
        if r["event"].as_object().is_some_and(Map::is_empty) {
            return Err("El evento debe acotar las oportunidades.".into());
        }
        if se_contradicen(&r["base"], &r["event"]) {
            return Err("Las condiciones de base y evento se contradicen.".into());
        }
    }
    Ok(r
        .iter()
        .filter(|(k, v)| !v.is_null() && (claves.contains(&k.as_str()) || permitidas.contains(&k.as_str())))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect())
}

/// `filtersValid` de la aplicación.
pub fn valido_para_la_aplicacion(filtro: &Value) -> Result<(), String> {
    let mut presupuesto = 0;
    if filtro_valido(filtro, 0, &mut presupuesto) {
        Ok(())
    } else {
        Err("condiciones no admitidas por la aplicación (consulta `catalogo`: campos, valores, \
             hasta 32 condiciones y cuatro niveles de all/any/exclude)."
            .into())
    }
}

fn filtro_valido(filtro: &Value, nivel: usize, presupuesto: &mut usize) -> bool {
    *presupuesto += 1;
    let Some(f) = filtro.as_object().filter(|_| nivel <= 4 && *presupuesto <= 32) else {
        return false;
    };
    for (clave, valor) in f {
        let ok = match clave.as_str() {
            "all" | "any" | "exclude" => valor.as_array().is_some_and(|hijos| {
                !hijos.is_empty() && hijos.iter().all(|h| filtro_valido(h, nivel + 1, presupuesto))
            }),
            "startingHand" => valor.as_str().is_some_and(mano_inicial_valida),
            "streetActions" => valor.as_object().is_some_and(|calles| {
                calles.iter().all(|(calle, accion)| {
                    CALLES.contains(&calle.as_str())
                        && accion.as_str().is_some_and(|a| ACCIONES.iter().any(|(codigo, _)| *codigo == a))
                })
            }),
            "details" => valor.as_array().is_some_and(|a| (1..=10).contains(&a.len()) &&
                a.iter().all(|v| v.as_str().is_some_and(crate::detalles::valid))),
            "wager" => valor.as_str().and_then(crate::apuestas::Wager::parse).is_some(),
            "namedPko" => valor.as_bool() == Some(true),
            "riverCallLost" | "threeBetPot" => valor.is_boolean(),
            "potMinBb" => valor.as_u64().is_some_and(|p| (1..=100000).contains(&p)),
            "stackBb" => valor.as_array().is_some_and(|a| a.len() == 2 &&
                matches!((a[0].as_u64(), a[1].as_u64()), (Some(lo), Some(hi))
                    if lo <= hi && (1..=100000).contains(&hi))),
            "from" | "to" => valor.as_i64().is_some_and(|n| n.abs() <= 253_402_300_799),
            "tableSize" => valor.as_i64().is_some_and(|n| (2..=16).contains(&n)),
            "stat" => valor.as_str().is_some_and(|s| {
                let b = s.as_bytes();
                (1..=80).contains(&b.len())
                    && b[0].is_ascii_alphabetic()
                    && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
            }),
            "outcome" => valor.as_str().is_some_and(|v| RESULTADOS.iter().any(|(c, _)| *c == v)),
            "sample" => matches!(valor.as_str(), Some("cases" | "opportunities")),
            d if DIMENSIONES.contains(&d) => {
                valor.as_str().is_some_and(|s| !s.trim().is_empty() && largo(s) <= 96)
            }
            _ => false,
        };
        if !ok {
            return false;
        }
    }
    let rango_vacio = matches!((f.get("from").and_then(Value::as_i64), f.get("to").and_then(Value::as_i64)),
        (Some(desde), Some(hasta)) if desde >= hasta);
    !(f.contains_key("sample") && !f.contains_key("stat")) && !rango_vacio
}

fn mano_inicial_valida(mano: &str) -> bool {
    let b = mano.as_bytes();
    let rango = |c: &u8| b"23456789TJQKA".contains(c);
    (b.len() == 2 || b.len() == 3 && matches!(b[2], b's' | b'o')) && b[..2].iter().all(rango)
}

/// Longitud como la mide la aplicación (unidades UTF-16 de JavaScript).
fn largo(texto: &str) -> usize {
    texto.encode_utf16().count()
}

/// `incompatibleDimensions`: solo una dimensión con un único valor por mano demuestra una
/// contradicción sin consultar datos.
fn se_contradicen(a: &Value, b: &Value) -> bool {
    for clave in DIMENSIONES.iter().chain(&["outcome", "startingHand"]) {
        if let (Some(x), Some(y)) = (a.get(*clave), b.get(*clave))
            && !x.is_null()
            && !y.is_null()
            && x != y
        {
            return true;
        }
    }
    let limite = |f: &Value, k: &str| f.get(k).and_then(Value::as_f64);
    let desde = limite(a, "from").unwrap_or(f64::NEG_INFINITY).max(limite(b, "from").unwrap_or(f64::NEG_INFINITY));
    let hasta = limite(a, "to").unwrap_or(f64::INFINITY).min(limite(b, "to").unwrap_or(f64::INFINITY));
    desde >= hasta
}

/// `mergeFilters` de la aplicación: une dos filtros y solo anida con «all» si chocan.
pub fn combinar(a: &Value, b: &Value) -> Value {
    let vacio = Map::new();
    let (x, y) = (a.as_object().unwrap_or(&vacio), b.as_object().unwrap_or(&vacio));
    if x.is_empty() {
        return Value::Object(y.clone());
    }
    if y.is_empty() {
        return Value::Object(x.clone());
    }
    if x.iter().any(|(k, v)| y.get(k).is_some_and(|w| w != v)) {
        return json!({ "all": [x, y] });
    }
    let mut unido = x.clone();
    unido.extend(y.iter().map(|(k, v)| (k.clone(), v.clone())));
    Value::Object(unido)
}

/// Las manos de una regla guardada: el filtro, o la muestra de una estadística propia.
pub fn seleccion_de_regla(id: &str, propias: &[Map<String, Value>], muestra: &str) -> Result<Value, String> {
    if let Some((_, _, filtro)) = oficiales().into_iter().find(|(oficial, _, _)| *oficial == id) {
        return Ok(filtro);
    }
    let regla = propias
        .iter()
        .find(|r| r["id"] == id)
        .ok_or_else(|| format!("No hay una regla guardada con el id «{id}». Consulta `listar_reglas`."))?;
    if regla["kind"] == "filter" {
        return Ok(regla["filter"].clone());
    }
    match muestra {
        "oportunidades" => Ok(regla["base"].clone()),
        "casos" => Ok(combinar(&regla["base"], &regla["event"])),
        _ => Err("La muestra debe ser «casos» u «oportunidades».".into()),
    }
}

/// Sustituye por su filtro cada id de regla que aparezca en `all`, `any` o `exclude`.
pub fn expandir(filtro: &Value, propias: &[Map<String, Value>]) -> Result<Value, String> {
    expandir_en(filtro, propias, 0)
}

fn expandir_en(filtro: &Value, propias: &[Map<String, Value>], nivel: usize) -> Result<Value, String> {
    let Some(f) = filtro.as_object() else {
        return Err("Un filtro debe ser un objeto JSON.".into());
    };
    if nivel > 8 {
        return Err("El filtro está anidado demasiado.".into());
    }
    let mut salida = Map::new();
    for (clave, valor) in f {
        let valor = match (clave.as_str(), valor) {
            ("all" | "any" | "exclude", Value::Array(hijos)) => Value::Array(
                hijos
                    .iter()
                    .map(|hijo| match hijo {
                        Value::String(id) => seleccion_de_regla(id, propias, "casos"),
                        otro => expandir_en(otro, propias, nivel + 1),
                    })
                    .collect::<Result<_, _>>()?,
            ),
            _ => valor.clone(),
        };
        salida.insert(clave.clone(), valor);
    }
    Ok(Value::Object(salida))
}

/// Lee, cambia y guarda las preferencias en una sola transacción, para no pisar un cambio
/// que la aplicación guarde al mismo tiempo.
pub fn modificar_preferencias<T>(
    library: &Library,
    cambio: impl FnOnce(&mut Map<String, Value>) -> Result<T, String>,
) -> Result<T, String> {
    let db = library.conexion();
    db.execute_batch("BEGIN IMMEDIATE").map_err(|e| format!("La biblioteca está ocupada: {e}"))?;
    let resultado = (|| {
        let mut p = preferencias(library)?;
        let valor = cambio(&mut p)?;
        library.set_preferences(&Value::Object(p)).map_err(|e| e.to_string())?;
        Ok(valor)
    })();
    let fin = if resultado.is_ok() { "COMMIT" } else { "ROLLBACK" };
    db.execute_batch(fin).map_err(|e| format!("No se pudieron guardar las reglas: {e}"))?;
    resultado
}

/// Guarda una regla nueva o reemplaza una propia. Devuelve su id.
pub fn guardar(
    p: &mut Map<String, Value>,
    definicion: Map<String, Value>,
    reemplaza: Option<&str>,
    en_resumen: bool,
) -> Result<String, String> {
    let mut reglas: Vec<Value> = p.get("rules").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut resumen = self::en_resumen(p);
    let es_stat = definicion["kind"] == "stat";
    let (id, posicion) = match reemplaza {
        Some(id) => {
            let posicion = reglas
                .iter()
                .position(|r| r["id"] == id)
                .ok_or_else(|| format!("No hay una regla propia con el id «{id}»."))?;
            if reglas[posicion]["kind"] != definicion["kind"] {
                return Err("Una regla guardada no cambia de tipo: crea una nueva.".into());
            }
            (id.to_owned(), Some(posicion))
        }
        None => {
            if reglas.len() >= LIMITE_REGLAS {
                return Err("La colección está llena: hay 100 reglas propias.".into());
            }
            (nuevo_id(&reglas), None)
        }
    };
    let mut guardada = Map::from_iter([("id".to_owned(), json!(id))]);
    guardada.extend(definicion);
    match posicion {
        Some(p) => reglas[p] = Value::Object(guardada),
        None => reglas.push(Value::Object(guardada)),
    }
    if es_stat && en_resumen && !resumen.contains(&id) {
        resumen.push(id.clone());
    }
    if !en_resumen {
        resumen.retain(|m| m != &id);
    }
    p.insert("rules".into(), Value::Array(reglas));
    p.insert("metricIds".into(), json!(resumen));
    Ok(id)
}

pub fn quitar(p: &mut Map<String, Value>, id: &str) -> Result<Value, String> {
    let mut reglas: Vec<Value> = p.get("rules").and_then(Value::as_array).cloned().unwrap_or_default();
    let posicion = reglas
        .iter()
        .position(|r| r["id"] == id)
        .ok_or_else(|| format!("No hay una regla propia con el id «{id}»."))?;
    let quitada = reglas.remove(posicion);
    let mut resumen = en_resumen(p);
    resumen.retain(|m| m != id);
    p.insert("rules".into(), Value::Array(reglas));
    p.insert("metricIds".into(), json!(resumen));
    Ok(quitada)
}

fn nuevo_id(reglas: &[Value]) -> String {
    loop {
        let mut texto = String::from("custom-");
        for parte in 0..3u64 {
            let mut h = RandomState::new().build_hasher();
            h.write_u64(parte);
            h.write_u128(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or_default(),
            );
            texto.push_str(&format!("{:08x}", h.finish() as u32));
        }
        if !reglas.iter().any(|r| r["id"] == texto.as_str()) {
            return texto;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acepta_y_rechaza_como_la_aplicacion() {
        // El mismo archivo lo comprueba qa/reglas-ui.test.cjs contra parseRule de la aplicación.
        let casos: Value = serde_json::from_str(include_str!("../../../qa/fixtures/reglas-paridad.json")).unwrap();
        for regla in casos["validas"].as_array().unwrap() {
            assert!(validar(regla).is_ok(), "debía aceptarse: {regla}");
        }
        for regla in casos["invalidas"].as_array().unwrap() {
            assert!(validar(regla).is_err(), "debía rechazarse: {regla}");
        }
    }

    #[test]
    fn combina_como_la_aplicacion() {
        assert_eq!(combinar(&json!({}), &json!({"game": "NLHE"})), json!({"game": "NLHE"}));
        assert_eq!(
            combinar(&json!({"game": "NLHE"}), &json!({"position": "BTN"})),
            json!({"game": "NLHE", "position": "BTN"})
        );
        assert_eq!(
            combinar(&json!({"position": "SB"}), &json!({"position": "BTN"})),
            json!({"all": [{"position": "SB"}, {"position": "BTN"}]})
        );
    }

    #[test]
    fn cada_archivo_de_la_carpeta_tiene_el_id_que_le_da_la_interfaz() {
        // qa/personalizacion-ui.test.cjs comprueba los mismos ids con personalId de la interfaz.
        let casos: Value = serde_json::from_str(include_str!("../../../qa/fixtures/reglas-paridad.json")).unwrap();
        let ids = casos["idsDeLaCarpeta"].as_object().unwrap();
        assert!(ids.len() >= 3);
        for (archivo, id) in ids {
            assert_eq!(id_de_la_carpeta(archivo), id.as_str().unwrap(), "{archivo}");
            assert!(id_valido(id.as_str().unwrap()));
        }
    }

    #[test]
    fn una_regla_de_la_carpeta_no_reemplaza_a_una_guardada_con_el_mismo_id() {
        let regla = |id: &str, nombre: &str| Map::from_iter([("id".into(), json!(id)), ("name".into(), json!(nombre))]);
        let todas = unir(
            vec![regla("custom-a", "guardada")],
            vec![regla("custom-a", "de la carpeta"), regla("custom-b", "otra")],
        );
        let nombres: Vec<&Value> = todas.iter().map(|r| &r["name"]).collect();
        assert_eq!(nombres, [&json!("guardada"), &json!("otra")]);
    }

    #[test]
    fn los_ids_nuevos_tienen_el_formato_de_la_aplicacion() {
        let id = nuevo_id(&[]);
        assert!(id_valido(&id), "{id}");
        assert_ne!(id, nuevo_id(&[]));
    }
}
