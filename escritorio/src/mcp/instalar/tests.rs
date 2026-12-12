use super::*;
use std::fs;
use std::io;
use tempfile::TempDir;

const EXE: &str = r"C:\Users\Ana Pérez\aiSuited Lite\aisuited-lite.exe";
const MARCA: &str = "20261210-192500";

fn entorno(temporal: &TempDir, windows: bool) -> Entorno {
    Entorno {
        windows,
        home: Some(temporal.path().join("Ana Pérez")),
        marca: MARCA.into(),
        ..Entorno::default()
    }
}

fn no_encontrado(_: &str, _: &[String]) -> io::Result<(bool, String)> {
    Err(io::ErrorKind::NotFound.into())
}

#[test]
fn rutas_globales_de_windows_macos_y_linux() {
    for (windows, home, hermes) in [
        (false, "/home/ana", ".hermes"),
        (false, "/Users/ana", ".hermes"),
        (true, r"C:\Users\Ana", "AppData/Local/hermes"),
    ] {
        let home = PathBuf::from(home);
        let local = windows.then(|| home.join("AppData").join("Local"));
        let mut e = Entorno {
            windows,
            home: Some(home.clone()),
            local_appdata: local,
            ..Entorno::default()
        };
        let esperadas = [
            Some(home.join(".claude.json")),
            Some(home.join(".codex/config.toml")),
            Some(home.join(".grok/config.toml")),
            Some(home.join(".gemini/config/mcp_config.json")),
            Some(home.join(".config/opencode/opencode.json")),
            Some(home.join(hermes).join("config.yaml")),
        ];
        assert_eq!(AGENTES.len(), esperadas.len());
        for (agente, esperada) in AGENTES.iter().zip(esperadas) {
            assert_eq!((agente.archivo.0)(&e), esperada, "{}", agente.nombre);
        }

        let xdg = home.join("preferencias");
        e.xdg_config_home = Some(xdg.clone());
        assert_eq!(ruta_opencode(&e), Some(xdg.join("opencode/opencode.json")));

        let perfiles = home.join("perfiles");
        e.hermes_home = Some(perfiles.clone());
        assert_eq!(ruta_hermes(&e), Some(perfiles.join("config.yaml")));
        e.hermes_home = Some(PathBuf::from("~/perfiles"));
        assert_eq!(ruta_hermes(&e), Some(perfiles.join("config.yaml")));

        if windows {
            let otro_disco = PathBuf::from(r"D:\Datos");
            e.hermes_home = None;
            e.local_appdata = Some(otro_disco.clone());
            assert_eq!(ruta_hermes(&e), Some(otro_disco.join("hermes/config.yaml")));
            e.local_appdata = None;
            assert_eq!(
                ruta_hermes(&e),
                Some(home.join("AppData/Local/hermes/config.yaml"))
            );
        }
    }
}

#[test]
fn opencode_elige_jsonc_si_es_el_unico_archivo_global() {
    let temporal = tempfile::tempdir().unwrap();
    let mut e = entorno(&temporal, false);
    e.xdg_config_home = Some(temporal.path().join("xdg"));
    let carpeta = temporal.path().join("xdg/opencode");
    fs::create_dir_all(&carpeta).unwrap();
    let jsonc = carpeta.join("opencode.jsonc");
    fs::write(&jsonc, "{}").unwrap();
    assert_eq!(ruta_opencode(&e), Some(jsonc));
    let json = carpeta.join("opencode.json");
    fs::write(&json, "{}").unwrap();
    assert_eq!(ruta_opencode(&e), Some(json));
}

#[test]
fn fusion_respaldo_reinstalacion_y_vuelta_atras_en_los_cuatro_formatos() {
    let temporal = tempfile::tempdir().unwrap();
    for (nombre, formato, original, conservado, entrada) in [
        (
            "agy.json",
            Formato::McpServers,
            "{\n    \"tema\": \"oscuro\",\n    \"mcpServers\": {\n        \"otro\": {\"command\":\"otro\",\"args\":[]}\n    }\n}\n",
            "        \"otro\": {\"command\":\"otro\",\"args\":[]}",
            "        \"aisuited\": {\n            \"args\": [",
        ),
        (
            "opencode.json",
            Formato::Opencode,
            "{\n  \"mcp\": {\n    \"servers\": {\n      \"otro\": {\"type\":\"local\",\"command\":[\"otro\"]}\n    }\n  }\n}\n",
            "      \"otro\": {\"type\":\"local\",\"command\":[\"otro\"]}",
            "      \"aisuited\": {\n        \"command\": [",
        ),
        (
            "grok.toml",
            Formato::Toml,
            "# Preferencias\ntema = 'oscuro'\n\n# Servidor de equipo\n[mcp_servers.otro]\ncommand = 'otro' # conservar\n",
            "# Servidor de equipo\n[mcp_servers.otro]\ncommand = 'otro' # conservar",
            "[mcp_servers.aisuited]",
        ),
        (
            "hermes.yaml",
            Formato::Yaml,
            "# Preferencias\r\ntema: oscuro\r\nmcp_servers:\r\n  # Servidor de equipo\r\n  otro:\r\n    command: otro\r\n    args: [] # conservar\r\n# Fin\r\n",
            "  # Servidor de equipo\r\n  otro:\r\n    command: otro\r\n    args: [] # conservar\r\n",
            "  aisuited:\r\n    command:",
        ),
    ] {
        let archivo = temporal.path().join(nombre);
        let primer_respaldo = temporal
            .path()
            .join(format!("{nombre}.aisuited-{MARCA}.bak"));
        let segundo_respaldo = temporal
            .path()
            .join(format!("{nombre}.aisuited-{MARCA}-2.bak"));
        fs::write(&archivo, original).unwrap();
        assert_eq!(
            editar(&archivo, formato, "aisuited", Some(EXE), MARCA).unwrap(),
            Cambio::Escrito(Some(primer_respaldo.clone())),
            "{nombre}"
        );
        let instalado = fs::read_to_string(&archivo).unwrap();
        assert!(instalado.contains(conservado), "{instalado}");
        assert!(instalado.contains(entrada), "{instalado}");
        assert_eq!(fs::read_to_string(&primer_respaldo).unwrap(), original);

        assert_eq!(
            editar(&archivo, formato, "aisuited", Some(EXE), MARCA).unwrap(),
            Cambio::Igual
        );
        assert_eq!(fs::read_to_string(&archivo).unwrap(), instalado);
        assert!(!segundo_respaldo.exists());

        assert_eq!(
            editar(&archivo, formato, "aisuited", None, MARCA).unwrap(),
            Cambio::Escrito(Some(segundo_respaldo.clone()))
        );
        assert_eq!(fs::read_to_string(&archivo).unwrap(), original, "{nombre}");
        assert_eq!(fs::read_to_string(&primer_respaldo).unwrap(), original);
        assert_eq!(fs::read_to_string(&segundo_respaldo).unwrap(), instalado);
    }
}

#[test]
fn opencode_v1_conserva_la_estructura_y_distingue_lite() {
    let temporal = tempfile::tempdir().unwrap();
    let archivo = temporal.path().join("opencode.json");
    fs::write(&archivo, "{\n  \"mcp\": {\n    \"aisuited\": {\"type\":\"local\",\"command\":[\"completo\",\"mcp\"]}\n  }\n}\n").unwrap();
    editar(
        &archivo,
        Formato::Opencode,
        "aisuited-lite",
        Some(EXE),
        MARCA,
    )
    .unwrap();
    let leer = || {
        serde_json::from_str::<serde_json::Value>(&fs::read_to_string(&archivo).unwrap()).unwrap()
    };
    let json = leer();
    assert_eq!(
        json["mcp"]["aisuited-lite"]["command"],
        serde_json::json!([EXE, "mcp"])
    );
    assert_eq!(json["mcp"]["aisuited"]["command"][0], "completo");
    assert!(json["mcp"].get("servers").is_none());
    editar(&archivo, Formato::Opencode, "aisuited-lite", None, MARCA).unwrap();
    let json = leer();
    assert!(json["mcp"].get("aisuited-lite").is_none());
    assert_eq!(json["mcp"]["aisuited"]["command"][0], "completo");
}

#[test]
fn jsonc_invalido_y_yaml_no_admitido_quedan_intactos() {
    let temporal = tempfile::tempdir().unwrap();
    for (nombre, formato, original) in [
        (
            "opencode.jsonc",
            Formato::Opencode,
            "{\n  // comentario\n  \"mcp\": {\n}\n",
        ),
        (
            "hermes.yaml",
            Formato::Yaml,
            "mcp_servers: {otro: {command: programa}}\n",
        ),
        ("hermes-tabs.yaml", Formato::Yaml, "mcp_servers:\n\totro:\n"),
        (
            "hermes-duplicado.yaml",
            Formato::Yaml,
            "mcp_servers: {}\nmcp_servers: {}\n",
        ),
    ] {
        let ruta = temporal.path().join(nombre);
        fs::write(&ruta, original).unwrap();
        for exe in [Some(EXE), None] {
            assert!(
                editar(&ruta, formato, "aisuited", exe, MARCA).is_err(),
                "{nombre}"
            );
            assert_eq!(fs::read_to_string(&ruta).unwrap(), original);
            assert!(
                !temporal
                    .path()
                    .join(format!("{nombre}.aisuited-{MARCA}.bak"))
                    .exists()
            );
        }
    }
}

#[test]
fn flujo_para_los_seis_agentes_con_comandos_falsos_y_archivos_temporales() {
    for windows in [false, true] {
        let temporal = tempfile::tempdir().unwrap();
        let e = entorno(&temporal, windows);
        let nombre = if windows { "aisuited-lite" } else { "aisuited" };
        let exe = Path::new(EXE);
        let home = e.home.as_ref().unwrap();
        fs::create_dir_all(home.join(".config/opencode")).unwrap();
        fs::create_dir_all(ruta_hermes(&e).unwrap().parent().unwrap()).unwrap();

        let mut ausente: Ejecutor = &mut no_encontrado;
        for agente in AGENTES.iter().take(4) {
            let (mensaje, error) = instalar_en(agente, nombre, EXE, &e, &mut ausente);
            assert!(mensaje.starts_with("no está instalado."), "{mensaje}");
            assert!(!error);
        }
        let mut llamadas = Vec::new();
        let mut ejecutar = |programa: &str, args: &[String]| {
            // En Windows, simula lanzadores npm .cmd y comprueba que se buscan tras el .exe.
            if windows && !programa.ends_with(".cmd") {
                return no_encontrado(programa, args);
            }
            let programa = programa.trim_end_matches(".cmd");
            llamadas.push((programa.to_owned(), args.to_vec()));
            match (programa, args[1].as_str()) {
                ("claude", _) => Ok((true, String::new())),
                ("codex", "add") => Ok((false, "already exists".into())),
                ("codex", "remove") => Ok((true, "No MCP server named aisuited".into())),
                ("grok" | "agy", _) => Ok((false, "configuración no accesible por CLI".into())),
                ("opencode", "add") => no_encontrado(programa, args),
                _ => panic!("orden inesperada para {programa}: {args:?}"),
            }
        };
        assert_eq!(instalar_con(nombre, exe, false, &e, &mut ejecutar), 0);
        for agente in &AGENTES[2..] {
            let (ruta, _) = agente.archivo;
            let guardado = fs::read_to_string(ruta(&e).unwrap()).unwrap();
            assert!(guardado.contains(nombre), "{guardado}");
            assert!(guardado.contains("Pérez"), "{guardado}");
            assert!(guardado.contains("mcp"), "{guardado}");
        }
        assert_eq!(desinstalar_con(nombre, &e, &mut ejecutar), 0);
        for agente in &AGENTES[2..] {
            let (ruta, _) = agente.archivo;
            assert!(
                !fs::read_to_string(ruta(&e).unwrap())
                    .unwrap()
                    .contains(nombre)
            );
        }
        let esperadas = [
            (
                "claude",
                args(&["mcp", "add", "--scope", "user", nombre, "--", EXE, "mcp"]),
            ),
            ("codex", args(&["mcp", "add", nombre, "--", EXE, "mcp"])),
            ("grok", args(&["mcp", "add", nombre, "--", EXE, "mcp"])),
            ("agy", args(&["mcp", "add", nombre, "--", EXE, "mcp"])),
            (
                "opencode",
                args(&["mcp", "add", nombre, "--global", "--", EXE, "mcp"]),
            ),
            (
                "claude",
                args(&["mcp", "remove", "--scope", "user", nombre]),
            ),
            ("codex", args(&["mcp", "remove", nombre])),
            ("grok", args(&["mcp", "remove", nombre])),
            ("agy", args(&["mcp", "remove", nombre])),
        ];
        assert_eq!(llamadas, esperadas.map(|(p, a)| (p.to_owned(), a)));
    }
}

#[test]
fn solo_mostrar_no_ejecuta_ordenes_ni_escribe_configuracion() {
    let temporal = tempfile::tempdir().unwrap();
    let e = entorno(&temporal, false);
    assert_eq!(
        instalar_con("aisuited", Path::new(EXE), true, &e, &mut |_, _| {
            panic!("solo mostrar ejecutó una orden");
        }),
        0
    );
    assert!(!e.home.unwrap().exists());
}

#[test]
fn config_muestra_los_seis_agentes_y_json_generico_para_ruta_de_windows() {
    let temporal = tempfile::tempdir().unwrap();
    let e = entorno(&temporal, true);
    let config = configuraciones_con("aisuited-lite", Path::new(EXE), &e);
    for encabezado in [
        "Claude Code",
        "Codex",
        "Grok Build",
        "Antigravity",
        "opencode",
        "Hermes",
    ] {
        assert!(config.contains(&format!("{encabezado}:\n")), "{config}");
    }
    for comando in [
        "claude mcp add --scope user aisuited-lite --",
        "codex mcp add aisuited-lite --",
        "grok mcp add aisuited-lite --",
        "agy mcp add aisuited-lite --",
        "opencode mcp add aisuited-lite --global --",
    ] {
        assert!(
            config.contains(&format!("{comando} \"{EXE}\" mcp")),
            "{config}"
        );
    }
    for ruta in [
        r"%USERPROFILE%\.codex\config.toml",
        r"%USERPROFILE%\.grok\config.toml",
        r"%USERPROFILE%\.gemini\config\mcp_config.json",
        r"%USERPROFILE%\.config\opencode\opencode.json",
        r"%USERPROFILE%\AppData\Local\hermes\config.yaml",
    ] {
        assert!(config.contains(ruta), "{config}");
    }
    assert!(config.contains(&format!("command: {}", serde_json::to_string(EXE).unwrap())));
    let (_, generico) = config
        .split_once("Otros clientes MCP (Claude Desktop, Cursor, VS Code…):\n")
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(generico).unwrap(),
        serde_json::json!({"mcpServers":{"aisuited-lite":{"command":EXE,"args":["mcp"]}}})
    );
}

#[test]
fn desinstala_opencode_jsonc_y_conserva_los_otros_campos_y_comentarios() {
    let temporal = tempfile::tempdir().unwrap();
    let e = entorno(&temporal, false);
    let archivo = e
        .home
        .as_ref()
        .unwrap()
        .join(".config/opencode/opencode.jsonc");
    fs::create_dir_all(archivo.parent().unwrap()).unwrap();
    let principal = archivo.with_extension("json");
    let json = r#"{"mcp":{"servers":{"aisuited":{"type":"local","command":["anterior","mcp"]},"otro":{"type":"local","command":["otro"]}}}}"#;
    for original in [
        r#"{
  // configuración del usuario
  "mcp": {
    "servers": {
      /* comentario junto al conector */ "aisuited": { "type": "local", "command": ["anterior", "mcp",], },
      "otro": {"type":"remote","url":"https://example.test/a/*b*/"}, // conservar
    },
  },
}
"#,
        r#"{
  // configuración del usuario
  "mcp": {
    "servers": {
      "otro": {"type":"remote","url":"https://example.test/a/*b*/"}, // conservar
      /* comentario junto al conector */ "aisuited": { "type": "local", "command": ["anterior", "mcp",], }
    },
  },
}
"#,
        r#"{
  // configuración del usuario
  "mcp": {
    "servers": {
      "otro": {"type":"remote","url":"https://example.test/a/*b*/"}, // conservar
      /* comentario junto al conector */ "aisuited": { "type": "local", "command": ["anterior", "mcp",], },
    },
  },
}
"#,
    ] {
        let original = original.replace('\n', "\r\n");
        fs::write(&archivo, &original).unwrap();
        fs::write(&principal, json).unwrap();
        assert_eq!(desinstalar_con("aisuited", &e, &mut no_encontrado), 0);
        let valores_json =
            serde_json::from_str::<serde_json::Value>(&fs::read_to_string(&principal).unwrap())
                .unwrap();
        assert!(valores_json["mcp"]["servers"].get("aisuited").is_none());
        assert!(valores_json["mcp"]["servers"].get("otro").is_some());
        let texto = fs::read_to_string(&archivo).unwrap();
        let valores = json::Documento::leer(&texto, true)
            .unwrap()
            .valor()
            .unwrap();
        assert!(
            valores["mcp"]["servers"].get("aisuited").is_none(),
            "{texto}"
        );
        assert_eq!(
            valores["mcp"]["servers"]["otro"]["url"],
            "https://example.test/a/*b*/"
        );
        for fragmento in [
            "// configuración del usuario\r\n",
            "/* comentario junto al conector */",
            r#""otro": {"type":"remote","url":"https://example.test/a/*b*/"}"#,
            "// conservar\r\n",
        ] {
            assert!(texto.contains(fragmento), "{fragmento}: {texto}");
        }
        assert!(!texto.replace("\r\n", "").contains('\n'));
    }
}

#[test]
fn reinstalar_en_los_seis_agentes_conserva_los_campos_del_usuario() {
    let temporal = tempfile::tempdir().unwrap();
    let mut e = entorno(&temporal, false);
    e.claude_config_dir = Some(temporal.path().join("claude-personal"));
    e.codex_home = Some(temporal.path().join("codex-personal"));
    let archivos = [
        (
            e.claude_config_dir.as_ref().unwrap().join(".claude.json"),
            r#"{"mcpServers":{"aisuited":{"type":"stdio","command":"viejo","args":["mcp"],"env":{"MODO":"propio"}}}}"#,
            r#""env":{"MODO":"propio"}"#,
        ),
        (
            e.codex_home.as_ref().unwrap().join("config.toml"),
            "[mcp_servers.aisuited]\ncommand = 'viejo' # preservar\nargs = ['mcp']\nstartup_timeout_sec = 77\n",
            "startup_timeout_sec = 77",
        ),
        (
            e.home.as_ref().unwrap().join(".grok/config.toml"),
            "[mcp_servers.aisuited]\ncommand = 'viejo'\nargs = ['mcp']\n[mcp_servers.aisuited.env]\nMODO = 'propio'\n",
            "[mcp_servers.aisuited.env]\nMODO = 'propio'",
        ),
        (
            e.home
                .as_ref()
                .unwrap()
                .join(".gemini/config/mcp_config.json"),
            r#"{"mcpServers":{"aisuited":{"command":"viejo","args":["mcp"],"timeoutSeconds":75}}}"#,
            r#""timeoutSeconds":75"#,
        ),
        (
            e.home
                .as_ref()
                .unwrap()
                .join(".config/opencode/opencode.jsonc"),
            r#"{
  "mcp": {
    "servers": {
      "aisuited": {
        "type": "local",
        "command": ["viejo", "mcp",], // comando anterior
        "environment": { "MODO": "propio // prueba", },
        "disabled": true,
      },
    },
  },
}"#,
            r#""environment": { "MODO": "propio // prueba", }"#,
        ),
        (
            e.home.as_ref().unwrap().join(".hermes/config.yaml"),
            "mcp_servers:\r\n  aisuited: # servidor\r\n    command: \"viejo # literal\" # comentario\r\n    args:\r\n      - mcp\r\n    env:\r\n      MODO: propio # usuario\r\n    disabled: true\r\n",
            "    env:\r\n      MODO: propio # usuario\r\n    disabled: true\r\n",
        ),
    ];
    for (ruta, contenido, _) in &archivos {
        fs::create_dir_all(ruta.parent().unwrap()).unwrap();
        fs::write(ruta, contenido).unwrap();
    }

    let mut nunca_cli = |programa: &str, _: &[String]| {
        panic!("reinstalar no debe ejecutar un add destructivo de {programa}");
    };
    assert_eq!(
        instalar_con("aisuited", Path::new(EXE), false, &e, &mut nunca_cli),
        0
    );
    for ((ruta, anterior, se_conserva), agente) in archivos.iter().zip(AGENTES) {
        let instalado = fs::read_to_string(ruta).unwrap();
        assert!(instalado.contains(se_conserva), "{instalado}");
        assert!(
            instalado.contains("Pérez") && !instalado.contains("viejo"),
            "{instalado}"
        );
        let respaldo = PathBuf::from(format!("{}.aisuited-{MARCA}.bak", ruta.display()));
        assert_eq!(fs::read_to_string(respaldo).unwrap(), *anterior);
        let (_, formato) = agente.archivo;
        assert_eq!(
            texto_editado(&instalado, formato, "aisuited", Some(EXE)).unwrap(),
            instalado
        );
    }
    let codex = fs::read_to_string(&archivos[1].0).unwrap();
    assert!(codex.contains("# preservar"));
    let opencode = fs::read_to_string(&archivos[4].0).unwrap();
    assert!(opencode.contains("// comando anterior") && opencode.contains("\"disabled\": true"));
    let hermes = fs::read_to_string(&archivos[5].0).unwrap();
    assert!(hermes.contains("# comentario") && hermes.contains("# servidor"));
}

#[test]
fn reinstalar_conserva_permisos_y_biblioteca() {
    let casos = [
        (Formato::Claude, r#"{"mcpServers":{"aisuited":{"command":"antes","args":["mcp","--solo-lectura","--datos","mi carpeta"]}}}"#),
        (Formato::McpServers, r#"{"mcpServers":{"aisuited":{"command":"antes","args":["mcp","--solo-lectura","--datos","mi carpeta"]}}}"#),
        (Formato::Toml, "[mcp_servers.aisuited]\ncommand='antes'\nargs=['mcp','--solo-lectura','--datos','mi carpeta']\n"),
        (Formato::Opencode, r#"{"mcp":{"servers":{"aisuited":{"command":["antes","mcp","--solo-lectura","--datos","mi carpeta",]}}}}"#),
        (Formato::Yaml, "mcp_servers:\n  aisuited:\n    command: antes\n    args:\n      - mcp\n      - --solo-lectura\n      - --datos\n      - mi carpeta\n"),
    ];
    for (formato, texto) in casos {
        let actualizado = texto_editado(texto, formato, "aisuited", Some("ahora")).unwrap();
        for parte in ["ahora", "--solo-lectura", "--datos", "mi carpeta"] {
            assert!(actualizado.contains(parte), "{actualizado}");
        }
        assert!(!actualizado.contains("antes"));
        assert_eq!(texto_editado(&actualizado, formato, "aisuited", Some("ahora")).unwrap(), actualizado);
    }
}
