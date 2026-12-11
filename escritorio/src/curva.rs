//! Sólo se suman resultados de la misma unidad y del mismo torneo si son fichas.
use super::{JOIN, Library, LibraryResult, StudyFilter};
use crate::lectores::hora::{local_del_sistema, utc_del_sistema};
use crate::util::{MICROS_PER_DAY, UNIX_EPOCH_MICROS};
use rusqlite::{params_from_iter, types::Value};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphPoint {
    pub from: i64,
    pub to: i64,
    pub hands: u64,
    pub net: f64,
    pub adjusted: Option<f64>,
    pub covered: u64,
    pub sampled: u64,
    pub showdown: Option<f64>,
    pub non_showdown: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    pub kind: &'static str,
    pub unit: String,
    pub points: Vec<GraphPoint>,
}

impl Library {
    pub fn result_graph(&self, filter: &StudyFilter) -> LibraryResult<Graph> {
        let mut sel = filter.selection()?;
        let all = StudyFilter::default().selection()?;
        // Inicio pide la moneda incluso si toda la biblioteca es de esa unidad.
        // El agregado permite demostrar la equivalencia sin leer cada mano.
        if let (Some(format), Some(currency)) = (&filter.format, &filter.currency) {
            let unit = StudyFilter {
                format: Some(format.clone()),
                currency: Some(currency.clone()),
                ..Default::default()
            };
            if sel.sql == unit.selection()?.sql && format == "cash" && currency != "unknown" {
                let homogeneous: bool = self.connection.query_row(
                    "SELECT NOT EXISTS (SELECT 1 FROM study_rollup_v1
                     WHERE n>0 AND (format IS NOT ?1 OR currency IS NOT ?2))",
                    [format, currency], |row| row.get(0),
                )?;
                if homogeneous { sel = all; }
            }
        }
        // En Inicio las unidades ya están agrupadas. Las dos fechas se obtienen
        // del índice cronológico sin recorrer el historial para descubrir su rango.
        let sql = if sel.values.is_empty() && sel.sql == StudyFilter::default().selection()?.sql {
            "SELECT format,currency,CASE WHEN format='tournament' THEN site || ':' || tournament ELSE '' END,
                (SELECT MIN(played_at) FROM hands),(SELECT MAX(played_at) FROM hands)
             FROM study_rollup_v1 WHERE n>0 GROUP BY 1,2,3 LIMIT 2".to_owned()
        } else {
            format!("SELECT s.format,s.currency,CASE WHEN s.format='tournament' THEN s.site || ':' || s.tournament ELSE '' END,
                MIN(h.played_at),MAX(h.played_at) {JOIN} {} GROUP BY 1,2,3 LIMIT 2", sel.sql)
        };
        let mut stmt = self.connection.prepare_cached(&sql)?;
        let mut rows = stmt.query(params_from_iter(&sel.values))?;
        let blank = |kind| Graph {
            kind,
            unit: String::new(),
            points: vec![],
        };
        let Some(row) = rows.next()? else {
            return Ok(blank("empty"));
        };
        let format: Option<String> = row.get(0)?;
        let currency: Option<String> = row.get(1)?;
        let tournament: Option<String> = row.get(2)?;
        let first: i64 = row.get(3)?;
        let last: i64 = row.get(4)?;
        let unit = match (format.as_deref(), currency, tournament) {
            (Some("cash"), Some(unit), _) if !unit.is_empty() && unit != "unknown" => unit,
            (Some("tournament"), _, Some(id))
                if !id.ends_with(':') && !id.ends_with(":unknown") =>
            {
                "chips".to_owned()
            }
            _ => return Ok(blank("choose")),
        };
        if rows.next()?.is_some() {
            return Ok(blank("choose"));
        }
        drop(rows);
        // Los tramos son días de la hora de este equipo: una sesión de noche cae en el mismo
        // día que en Sesiones y en los filtros de fecha. Un día local se numera desde
        // 0001-01-01 con la hora de la pared de cada mano (`aisuited_hora_local`).
        let local_day = |us: i64| local_del_sistema(us).div_euclid(MICROS_PER_DAY);
        let first_day = local_day(first);
        let last_day = local_day(last);
        let width = (last_day - first_day) / 120 + 1;
        // Inicio de un día local en segundos Unix (con su desfase, que cambia con la hora de verano).
        let midnight = |day: i64| (utc_del_sistema(day * MICROS_PER_DAY) - UNIX_EPOCH_MICROS).div_euclid(1_000_000);
        // Las fechas de inicio y el ancho se derivan exclusivamente de enteros almacenados.
        let sql = format!(
            "SELECT (aisuited_hora_local(h.played_at)/{MICROS_PER_DAY}-{first_day})/?1 AS bin,COUNT(*),SUM(h.result),
             SUM(CASE WHEN s.showdown THEN h.result ELSE 0 END),COUNT(s.showdown),
             SUM(CASE WHEN e.status IN (1,2) THEN e.net ELSE h.result END),
             COUNT(CASE WHEN e.status IN (0,1,2) THEN 1 END),
             COUNT(CASE WHEN e.status=2 THEN 1 END)
             {JOIN} LEFT JOIN hero_allin_ev e ON e.hand_id=h.id {} GROUP BY bin ORDER BY bin",
            sel.sql
        );
        let mut values = vec![Value::Integer(width)];
        values.extend(sel.values);
        let mut query = self.connection.prepare_cached(&sql)?;
        let mut rows = query.query(params_from_iter(values))?;
        let mut points = Vec::new();
        let mut net = 0.;
        let mut showdown = Some(0.);
        let mut adjusted = 0.;
        while let Some(row) = rows.next()? {
            let bucket: i64 = row.get(0)?;
            let count: i64 = row.get(1)?;
            net += row.get::<_, f64>(2)?;
            if row.get::<_, i64>(4)? == count {
                if let Some(sum) = &mut showdown {
                    *sum += row.get::<_, f64>(3)?;
                }
            } else {
                showdown = None;
            }
            // Como en los trackers de referencia, una mano sin ajuste posible (otra
            // modalidad, seguro de GG, varios botes con rake…) suma su resultado real y
            // la cobertura lo declara. Antes la primera de ellas cortaba la línea para
            // siempre y el KPI de Resumen quedaba en «—».
            let covered: i64 = row.get(6)?;
            adjusted += row.get::<_, f64>(5)?;
            let start = first_day + width * bucket;
            points.push(GraphPoint {
                from: midnight(start),
                to: midnight(start + width),
                hands: u64::try_from(count)?,
                net,
                adjusted: Some(adjusted),
                covered: covered.try_into()?,
                sampled: row.get::<_, i64>(7)?.try_into()?,
                showdown,
                non_showdown: showdown.map(|sd| net - sd),
            });
        }
        // Una biblioteca anterior al ajuste no tiene ninguna mano evaluada: sin línea.
        if points.iter().all(|p| p.covered == 0) {
            for point in &mut points {
                point.adjusted = None;
            }
        }
        Ok(Graph {
            kind: "data",
            unit,
            points,
        })
    }
}
