//! Edición por posiciones. Serde valida el JSON, con espacios en lugar de los comentarios y las
//! comas finales de JSONC. Se aplican los cambios al texto original, usando las mismas posiciones.

use indexmap::IndexMap;
use serde_json::{Value, value::RawValue};
use std::ops::Range;

pub(super) struct Documento<'a> {
    original: &'a str,
    json: String,
    comas_finales: Vec<usize>,
}

struct Campo {
    nombre: String,
    clave: usize,
    valor: Range<usize>,
    coma: Option<usize>,
}

impl<'a> Documento<'a> {
    pub(super) fn leer(original: &'a str, admite_jsonc: bool) -> Result<Self, String> {
        let mut json = original.as_bytes().to_vec();
        let mut comas_finales = Vec::new();
        if admite_jsonc {
            let mut indice = 0;
            let mut anterior = None;
            while indice < json.len() {
                match json[indice] {
                    b'"' => {
                        indice = fin_de_cadena(&json, indice);
                        anterior = Some(indice);
                    }
                    b'/' if json.get(indice + 1) == Some(&b'/') => {
                        let fin = json[indice..]
                            .iter()
                            .position(|b| matches!(b, b'\n' | b'\r'))
                            .map_or(json.len(), |n| indice + n);
                        json[indice..fin].fill(b' ');
                        indice = fin;
                        continue;
                    }
                    b'/' if json.get(indice + 1) == Some(&b'*') => {
                        let fin = json[indice + 2..]
                            .windows(2)
                            .position(|par| par == b"*/")
                            .ok_or("comentario JSONC sin cerrar")?
                            + indice
                            + 4;
                        for byte in &mut json[indice..fin] {
                            if !matches!(byte, b'\n' | b'\r') {
                                *byte = b' ';
                            }
                        }
                        indice = fin;
                        continue;
                    }
                    b'}' | b']' => {
                        if let Some(coma) = anterior
                            && json[coma] == b','
                        {
                            json[coma] = b' ';
                            comas_finales.push(coma);
                        }
                        anterior = Some(indice);
                    }
                    byte if !byte.is_ascii_whitespace() => anterior = Some(indice),
                    _ => {}
                }
                indice += 1;
            }
        }
        Ok(Self {
            original,
            json: String::from_utf8(json).expect("los comentarios se reemplazan por espacios"),
            comas_finales,
        })
    }

    pub(super) fn valor(&self) -> Result<Value, serde_json::Error> {
        serde_json::from_str(&self.json)
    }

    fn campos(&self, rango: Range<usize>) -> Result<Vec<Campo>, String> {
        let texto = &self.json[rango.clone()];
        let objeto: IndexMap<String, &RawValue> = serde_json::from_str(texto)
            .map_err(|e| format!("se esperaba un objeto JSON válido ({e})"))?;
        let base = self.json.as_ptr() as usize;
        let mut desde = rango.start + 1;
        let mut campos = Vec::new();
        for (nombre, valor) in objeto {
            let inicio = valor.get().as_ptr() as usize - base;
            let fin = inicio + valor.get().len();
            let prefijo = self
                .json
                .get(desde..inicio)
                .ok_or("claves JSON duplicadas")?;
            let clave = inicio - prefijo.trim_start().len();
            let nombre_texto = prefijo
                .trim()
                .strip_suffix(':')
                .ok_or("clave JSON ambigua")?;
            if serde_json::from_str::<String>(nombre_texto).as_deref().ok() != Some(nombre.as_str())
            {
                return Err("claves JSON duplicadas o ambiguas".into());
            }
            let resto = &self.json[fin..rango.end];
            let coma = if resto.trim_start().starts_with(',') {
                Some(rango.end - resto.trim_start().len())
            } else {
                self.comas_finales
                    .iter()
                    .copied()
                    .find(|c| (fin..rango.end).contains(c))
            };
            desde = coma.map_or(fin, |c| c + 1);
            campos.push(Campo {
                nombre,
                clave,
                valor: inicio..fin,
                coma,
            });
        }
        Ok(campos)
    }

    fn editar(&self, ruta: &[&str], valor: Option<&Value>) -> Result<String, String> {
        let contenido = self.json.trim();
        let inicio = self.json.len() - self.json.trim_start().len();
        let mut objeto = inicio..inicio + contenido.len();
        let mut nuevo = self.original.to_owned();
        for (nivel, &clave) in ruta.iter().enumerate() {
            let campos = self.campos(objeto.clone())?;
            let ultimo = nivel + 1 == ruta.len();
            let Some(indice) = campos.iter().position(|campo| campo.nombre == clave) else {
                if let Some(valor) = valor {
                    let rama = ruta[nivel + 1..].iter().rev().fold(
                        valor.clone(),
                        |rama, clave| serde_json::json!({ *clave: rama }),
                    );
                    self.insertar(&mut nuevo, &objeto, campos.last(), nivel, clave, &rama);
                }
                break;
            };
            let campo = &campos[indice];
            if !ultimo {
                objeto = campo.valor.clone();
                continue;
            }
            match valor {
                None => self.quitar(&mut nuevo, &campos, indice),
                Some(valor)
                    if serde_json::from_str::<Value>(&self.json[campo.valor.clone()])
                        .ok()
                        .as_ref()
                        == Some(valor) => {}
                Some(valor) => nuevo.replace_range(campo.valor.clone(), &valor.to_string()),
            }
        }
        Ok(nuevo)
    }

    fn insertar(
        &self,
        nuevo: &mut String,
        objeto: &Range<usize>,
        ultimo: Option<&Campo>,
        nivel: usize,
        clave: &str,
        valor: &Value,
    ) {
        let unidad = super::sangria_json(self.original);
        let fin = if self.original.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let sangria = unidad.repeat(nivel + 1);
        let clave = serde_json::to_string(clave).expect("clave JSON");
        let valor = super::sangrar_json(
            &serde_json::to_string_pretty(valor).expect("valor JSON"),
            nivel + 1,
            &unidad,
        );
        let valor = valor.replace('\n', fin);
        let propiedad = format!("{sangria}{clave}: {valor}");
        let cierre = objeto.end - 1;
        if let Some(ultimo) = ultimo {
            let desde = ultimo.coma.map_or(ultimo.valor.end, |c| c + 1);
            if ultimo.coma.is_some() || !self.original[desde..cierre].trim().is_empty() {
                let antes_del_cierre =
                    self.original[..cierre]
                        .rfind('\n')
                        .map(|n| n + 1)
                        .filter(|&n| {
                            (desde..=cierre).contains(&n)
                                && self.original[n..cierre].trim().is_empty()
                        });
                let posicion = antes_del_cierre.unwrap_or(cierre);
                let sufijo = if ultimo.coma.is_some() { "," } else { "" };
                let propiedad = if antes_del_cierre.is_some() {
                    format!("{propiedad}{sufijo}{fin}")
                } else {
                    format!("{fin}{propiedad}{sufijo}{fin}{}", unidad.repeat(nivel))
                };
                nuevo.insert_str(posicion, &propiedad);
                if ultimo.coma.is_none() {
                    nuevo.insert(ultimo.valor.end, ',');
                }
            } else {
                nuevo.insert_str(desde, &format!(",{fin}{propiedad}"));
            }
        } else {
            nuevo.insert_str(
                cierre,
                &format!("{fin}{propiedad}{fin}{}", unidad.repeat(nivel)),
            );
        }
    }

    fn quitar(&self, nuevo: &mut String, campos: &[Campo], indice: usize) {
        let campo = &campos[indice];
        if let Some(coma) = campo.coma {
            nuevo.remove(coma);
        } else if let Some(anterior) = indice.checked_sub(1).and_then(|i| campos[i].coma) {
            if self.original[anterior + 1..campo.clave].trim().is_empty() {
                nuevo.replace_range(anterior..campo.valor.end, "");
                return;
            }
            nuevo.replace_range(campo.clave..campo.valor.end, "");
            nuevo.remove(anterior);
            return;
        }
        nuevo.replace_range(campo.clave..campo.valor.end, "");
    }
}

fn fin_de_cadena(bytes: &[u8], inicio: usize) -> usize {
    let mut indice = inicio + 1;
    while indice < bytes.len() {
        match bytes[indice] {
            b'"' => break,
            b'\\' => indice += 2,
            _ => indice += 1,
        }
    }
    indice.min(bytes.len() - 1)
}

pub(super) fn servidor(
    texto: &str,
    jsonc: bool,
    claves: &[&str],
    nombre: &str,
    campos: Option<&Value>,
) -> Result<String, String> {
    if texto.trim().is_empty() && campos.is_none() {
        return Ok(texto.to_owned());
    }
    let mut nuevo = if texto.trim().is_empty() {
        "{}\n".to_owned()
    } else {
        texto.to_owned()
    };
    let mut ruta = claves.to_vec();
    ruta.push(nombre);
    if let Some(campos) = campos {
        let datos = Documento::leer(&nuevo, jsonc)?;
        let existente = ruta.iter().try_fold(
            datos.valor().map_err(|e| format!("JSON inválido ({e})"))?,
            |padre, clave| match padre {
                Value::Object(mut mapa) => Ok(mapa.remove(*clave).unwrap_or(Value::Null)),
                Value::Null => Ok(Value::Null),
                _ => Err(format!("«{clave}» no está en un objeto")),
            },
        )?;
        if existente.is_null() {
            return datos.editar(&ruta, Some(campos));
        }
        for (clave, valor) in campos.as_object().expect("campos del conector") {
            if clave == "args" && existente.get(clave).is_some() {
                continue;
            }
            // opencode agrupa el ejecutable y los argumentos en una sola lista.
            let mut comando;
            let valor = if clave == "command" && valor.is_array() && existente.get(clave).is_some() {
                let actual = existente[clave].as_array().ok_or("comando de opencode no reconocido")?;
                if actual.get(1).and_then(Value::as_str) != Some("mcp") {
                    return Err("comando de opencode personalizado; actualiza la ruta a mano".into());
                }
                if actual[0] == valor[0] {
                    continue;
                }
                comando = existente[clave].clone();
                comando[0] = valor[0].clone();
                &comando
            } else {
                valor
            };
            ruta.push(clave);
            nuevo = Documento::leer(&nuevo, jsonc)?.editar(&ruta, Some(valor))?;
            ruta.pop();
        }
        Ok(nuevo)
    } else {
        Documento::leer(&nuevo, jsonc)?.editar(&ruta, None)
    }
}
