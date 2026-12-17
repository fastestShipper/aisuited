//! Atajos exactos por perfil. La interfaz y MCP pasan por las mismas
//! operaciones. No se guarda ninguna búsqueda sin una acción de guardado.
use super::reglas;
use crate::Library;
use crate::library::analisis::stat_catalog;
use rquickjs::{Context, Function, Runtime};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

const OCUPADO: &str = "No se pudo abrir el vocabulario.";
const INVALIDO: &str = "Revisa la frase y las condiciones.";
const CHOQUE: &str = "La app ya reconoce esta expresión. Elige otra.";
const REPETIDA: &str = "Ya tienes ese atajo. Edítalo o elige otra frase.";
const AUSENTE: &str = "El atajo ya no está en este perfil.";
const MAX: i64 = 200;

// Solo se ejecuta el intérprete empaquetado, sin cargador de módulos,
// acceso al disco, consola ni red. Los argumentos se pasan como datos.
// El validador nativo aplica el mismo contrato que filtersValid en la web.
const INTERPRETE: &str = concat!(
    include_str!("../../../ui/consultas.js"),
    r#"
function filtersValid(filter){return validaFiltro(JSON.stringify(filter))}
function analizar(texto, comprobar) {
  const aviso={}, clave=claveFrase(texto), filtro=consultaLocal(texto,new Date(),aviso);
  const reservada=!!filtro || !clave || (comprobar && (
    palabrasPoker.has(clave) || Object.hasOwn(terminosChinos,clave) ||
    /^(?:flop|turn|river|preflop|ahora|now|agora|c-?bet|donk|probe)$/.test(clave) ||
    /^(?:ahora|now|agora) /.test(clave) ||
    /\b(?:no|not|never|nunca|jamas|nao|nicht|kein)\b/.test(clave) ||
    !!consultaLocal(texto+" river") || !!consultaLocal(texto+" flop")
  ));
  return JSON.stringify({clave,filtro,reservada,resto:aviso.resto});
}
// La misma lectura tolerante que la búsqueda de la app. Solo la pide probar_frase.
function tolerante(texto) {
  return JSON.stringify(analizarFrase(texto,new Date()));
}
function diccionario(){
  return JSON.stringify({sinonimos:equivalenciasPoker,chino:terminosChinos,
   calles:["preflop","flop","turn","river"],posiciones:["BB","SB","BTN","CO","HJ","LJ","EP"],
   acciones:["check","call","bet","raise","fold","check-call","check-raise","bet-call","bet-fold","shove","overbet","all-in"]});
}
"#
);

// Cada llamada tiene su propio plazo de 3 s: una lista larga de atajos no agota el de las demás.
struct Motor(Context, std::sync::Arc<std::sync::Mutex<std::time::Instant>>);
const PLAZO: std::time::Duration = std::time::Duration::from_secs(3);
impl Motor {
    fn new() -> Result<Self, String> {
        let rt = Runtime::new().map_err(|_| OCUPADO)?;
        rt.set_memory_limit(16 * 1024 * 1024);
        rt.set_max_stack_size(512 * 1024);
        let deadline = std::sync::Arc::new(std::sync::Mutex::new(std::time::Instant::now() + PLAZO));
        let limite = deadline.clone();
        rt.set_interrupt_handler(Some(Box::new(move || {
            limite.lock().is_ok_and(|d| std::time::Instant::now() > *d)
        })));
        let ctx = Context::full(&rt).map_err(|_| OCUPADO)?;
        ctx.with(|c| {
            let validate = Function::new(c.clone(), |text: String| {
                serde_json::from_str::<Value>(&text)
                    .is_ok_and(|f| reglas::valido_para_la_aplicacion(&f).is_ok())
            })?;
            c.globals().set("validaFiltro", validate)?;
            c.eval::<(), _>(INTERPRETE)
        })
        .map_err(|_| OCUPADO)?;
        Ok(Self(ctx, deadline))
    }
    fn run(&self, name: &str, input: &str, check: bool) -> Result<Value, String> {
        *self.1.lock().map_err(|_| OCUPADO)? = std::time::Instant::now() + PLAZO;
        let text = self
            .0
            .with(|c| {
                let f: Function = c.globals().get(name)?;
                f.call::<_, String>((input, check))
            })
            .map_err(|_| OCUPADO)?;
        serde_json::from_str(&text).map_err(|_| OCUPADO.into())
    }
}

fn admite(f: &Value) -> bool {
    let Some(obj) = f.as_object() else {
        return false;
    };
    !obj.is_empty()
        && obj.iter().all(|(k, v)| match k.as_str() {
            "stat" => stat_catalog().iter().any(|s| v == s.id),
            "position" => ["SB", "BB", "BTN", "CO", "MP1", "MP2", "EP"]
                .iter()
                .any(|s| v == *s),
            "streetActions" => v.as_object().is_some_and(|m| !m.is_empty()),
            "all" | "any" | "exclude" => v.as_array().is_some_and(|items| items.iter().all(admite)),
            "riverCallLost" => v == true,
            _ => true,
        })
}
fn entrada(args: &Value) -> Result<&str, String> {
    let s = args["frase"].as_str().ok_or(INVALIDO)?.trim();
    if s.is_empty() || s.encode_utf16().count() > 180 || s.chars().any(char::is_control) {
        return Err(INVALIDO.into());
    }
    Ok(s)
}
fn sql(_: rusqlite::Error) -> String {
    OCUPADO.into()
}

fn lista(db: &rusqlite::Connection, motor: &Motor, completa: bool) -> Result<Value, String> {
    let mut query = db
        .prepare("SELECT id,phrase,conditions FROM vocabulary ORDER BY phrase_key LIMIT 201")
        .map_err(sql)?;
    let mut entries = Vec::new();
    let mut rows = query.query([]).map_err(sql)?;
    while let Some(row) = rows.next().map_err(sql)? {
        let id: String = row.get(0).map_err(sql)?;
        let phrase: String = row.get(1).map_err(sql)?;
        let filter: Value =
            serde_json::from_str(&row.get::<_, String>(2).map_err(sql)?).map_err(|_| INVALIDO)?;
        let collision = motor.run("analizar", &phrase, true)?;
        entries.push(
            json!({"id":id,"frase":phrase,"filtro":filter,"conflicto":collision["reservada"]}),
        );
    }
    let mut result = json!({"propias":entries});
    if completa {
        result["incluido"] = motor.run("diccionario", "", false)?;
    }
    Ok(result)
}

fn probar(db: &rusqlite::Connection, motor: &Motor, text: &str) -> Result<Value, String> {
    let parsed = motor.run("analizar", text, true)?;
    let key = parsed["clave"].as_str().ok_or(INVALIDO)?;
    if !parsed["filtro"].is_null() && reglas::valido_para_la_aplicacion(&parsed["filtro"]).is_ok() {
        return Ok(json!({"origen":"incluido","filtro":parsed["filtro"],"completo":true,"noEntendido":[]}));
    }
    if parsed["reservada"] == false {
        let saved: Option<String> = db
            .query_row(
                "SELECT conditions FROM vocabulary WHERE phrase_key=?",
                [key],
                |r| r.get(0),
            )
            .optional()
            .map_err(sql)?;
        if let Some(saved) = saved {
            let filtro: Value = serde_json::from_str(&saved).map_err(|_| INVALIDO)?;
            reglas::valido_para_la_aplicacion(&filtro)?;
            if !admite(&filtro) {
                return Err(INVALIDO.into());
            }
            return Ok(json!({"origen":"propio","filtro":filtro,"completo":true,"noEntendido":[]}));
        }
    }
    // Igual que en la app: se busca con lo entendido y se nombra siempre lo que quedó fuera.
    // Una negación o la jugada de otro jugador nunca se deja de lado: bloquea el filtro.
    let tolerante = &motor.run("tolerante", text, false)?;
    let filtro = &tolerante["filtro"];
    if !filtro.is_null() && reglas::valido_para_la_aplicacion(filtro).is_ok() && admite(filtro) {
        let completo = tolerante["completo"] == true;
        return Ok(json!({
            "origen": if completo { "incluido" } else { "parcial" },
            "filtro": filtro,
            "completo": completo,
            "entendido": tolerante["entendido"],
            "noEntendido": tolerante["noEntendido"],
        }));
    }
    Ok(json!({
        "origen":"desconocido","filtro":null,"completo":false,
        "resto":parsed["resto"],"reservada":parsed["reservada"],
        "bloqueo":tolerante["bloqueo"],"noEntendido":tolerante["noEntendido"],
    }))
}

/// No mezclar con set_preferences: un cambio de tema desde otra ventana
/// no debe deshacer una edición del agente.
pub fn ejecutar(library: &Library, operacion: &str, args: &Value) -> Result<Value, String> {
    let db = library.conexion();
    match operacion {
        "listar_vocabulario" | "personales" => {
            lista(db, &Motor::new()?, operacion == "listar_vocabulario")
        }
        "probar_frase" => probar(db, &Motor::new()?, entrada(args)?),
        "quitar_frase" => {
            let id = args["id"].as_str().ok_or(AUSENTE)?;
            if db
                .execute("DELETE FROM vocabulary WHERE id=?", [id])
                .map_err(sql)?
                != 1
            {
                return Err(AUSENTE.into());
            }
            Ok(json!({"quitada":id}))
        }
        "guardar_frase" => {
            let phrase = entrada(args)?;
            let filter = &args["filtro"];
            reglas::valido_para_la_aplicacion(filter).map_err(|_| INVALIDO)?;
            let data = filter.to_string();
            if data.len() > 8192 || !admite(filter) {
                return Err(INVALIDO.into());
            }
            let parsed = Motor::new()?.run("analizar", phrase, true)?;
            let key = parsed["clave"].as_str().ok_or(INVALIDO)?;
            if parsed["reservada"] == true || !key.chars().any(char::is_alphabetic) {
                return Err(CHOQUE.into());
            }
            let tx =
                rusqlite::Transaction::new_unchecked(db, rusqlite::TransactionBehavior::Immediate)
                    .map_err(sql)?;
            let id = match args.get("id") {
                Some(value) => value
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or(AUSENTE)?
                    .to_owned(),
                None => {
                    let count: i64 = tx
                        .query_row("SELECT count(*) FROM vocabulary", [], |r| r.get(0))
                        .map_err(sql)?;
                    if count >= MAX {
                        return Err("Se alcanzó el límite de 200 atajos.".into());
                    }
                    tx.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))
                        .map_err(sql)?
                }
            };
            if tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM vocabulary WHERE phrase_key=? AND id<>?)",
                    params![key, id],
                    |r| r.get::<_, bool>(0),
                )
                .map_err(sql)?
            {
                return Err(REPETIDA.into());
            }
            let statement = if args.get("id").is_some() {
                "UPDATE vocabulary SET phrase_key=?1,phrase=?2,conditions=?3 WHERE id=?4"
            } else {
                "INSERT INTO vocabulary(phrase_key,phrase,conditions,id) VALUES(?1,?2,?3,?4)"
            };
            if tx
                .execute(statement, params![key, phrase, data, id])
                .map_err(sql)?
                != 1
            {
                return Err(AUSENTE.into());
            }
            tx.commit().map_err(sql)?;
            Ok(json!({"id":id,"frase":phrase,"filtro":filter}))
        }
        _ => Err(INVALIDO.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atajos_sobreviven_a_preferencias_copias_y_nuevas_palabras_de_fabrica() {
        let dir = tempfile::tempdir().unwrap();
        let db = Library::open(&dir.path().join("perfil.db")).unwrap();
        let filter = json!({"outcome":"won"});
        let args = json!({"frase":"Mi final feliz","filtro":filter});
        ejecutar(&db, "guardar_frase", &args).unwrap();
        db.auto_backup_if_due().unwrap();
        assert!(db.backup_status().unwrap().last_at.is_some());
        db.set_preferences(&json!({"lang":"pt"})).unwrap();
        let backup = db.backup_to(dir.path()).unwrap();
        let mut other = Library::open(&dir.path().join("otro.db")).unwrap();
        other
            .restore_from(std::path::Path::new(&backup.file))
            .unwrap();
        let motor = Motor::new().unwrap();
        assert_eq!(
            probar(other.conexion(), &motor, "mi final feliz").unwrap()["filtro"],
            filter
        );
        // Simula un atajo antiguo que la app ya interpreta en una versión nueva.
        other
            .conexion()
            .execute(
                "UPDATE vocabulary SET phrase='call river', phrase_key='call river'",
                [],
            )
            .unwrap();
        assert_eq!(
            lista(other.conexion(), &motor, false).unwrap()["propias"][0]["conflicto"],
            true
        );
        assert_eq!(
            probar(other.conexion(), &motor, "call river").unwrap()["origen"],
            "incluido"
        );
    }

    #[test]
    fn probar_busca_con_lo_entendido_y_nunca_salta_una_negacion() {
        let dir = tempfile::tempdir().unwrap();
        let db = Library::open(&dir.path().join("perfil.db")).unwrap();
        let motor = Motor::new().unwrap();
        let parcial = probar(db.conexion(), &motor, "hands where I raised the river as a bluff").unwrap();
        assert_eq!(parcial["origen"], "parcial");
        assert_eq!(parcial["completo"], false);
        assert_eq!(parcial["filtro"], json!({"streetActions":{"river":"r"}}));
        assert_eq!(parcial["noEntendido"], json!(["bluff"]));
        // Un atajo propio con la frase exacta gana a la lectura parcial.
        let propio = json!({"outcome":"won"});
        ejecutar(&db, "guardar_frase", &json!({"frase":"hands where I raised the river as a bluff","filtro":propio})).unwrap();
        let ahora = probar(db.conexion(), &motor, "Hands where I raised the river as a bluff").unwrap();
        assert_eq!((ahora["origen"].as_str(), &ahora["filtro"]), (Some("propio"), &propio));
        for (frase, bloqueo) in [
            ("manos donde no pagué el river", "negacion"),
            ("mãos em que eu não foldei para o 3bet", "negacion"),
            ("hands where villain bet the turn and I folded", "rival"),
            ("manos donde el villano hizo 3bet", "tercera"),
        ] {
            let r = probar(db.conexion(), &motor, frase).unwrap();
            assert_eq!(r["filtro"], Value::Null, "{frase}");
            assert_eq!(r["bloqueo"], bloqueo, "{frase}");
        }
        let completa = probar(db.conexion(), &motor, "quiero ver todas las veces que hice check-raise en el turn desde la ciega grande").unwrap();
        assert_eq!((completa["origen"].as_str(), completa["completo"].as_bool()), (Some("incluido"), Some(true)));
    }

    #[test]
    fn mismo_corpus_en_el_motor_del_conector() {
        let motor = Motor::new().unwrap();
        for line in include_str!("../../../qa/fixtures/frases.jsonl").lines() {
            let (lang, phrase, expected): (String, String, Value) =
                serde_json::from_str(line).unwrap();
            let actual = motor.run("analizar", &phrase, false).unwrap();
            assert_eq!(actual["filtro"], expected, "{lang}: {phrase}");
            reglas::valido_para_la_aplicacion(&expected).unwrap();
        }
    }
}
