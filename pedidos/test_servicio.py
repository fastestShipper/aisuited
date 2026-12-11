import unittest

from servicio import application


class OrigenPedidosTest(unittest.TestCase):
    def preflight(self, origin):
        headers = []
        body = b"".join(application(
            {"PATH_INFO": "/api/pedidos", "REQUEST_METHOD": "OPTIONS", "HTTP_ORIGIN": origin},
            lambda status, response_headers: headers.append((status, dict(response_headers))),
        ))
        (status, response_headers), = headers
        return status, response_headers, body

    def test_admite_el_sitio_oficial_y_las_aplicaciones_de_escritorio(self):
        for origin in ("https://aisuited.net", "tauri://localhost", "http://tauri.localhost",
                       "https://tauri.localhost"):
            with self.subTest(origin=origin):
                status, headers, body = self.preflight(origin)
                self.assertEqual(status, "204 No Content")
                self.assertEqual(headers["Access-Control-Allow-Origin"], origin)
                self.assertEqual(headers["Access-Control-Allow-Methods"], "POST")
                self.assertEqual(body, b"")

    def test_rechaza_un_dominio_que_solo_empieza_con_el_sitio_oficial(self):
        status, headers, _ = self.preflight("https://aisuited.net.example.test")
        self.assertEqual(status, "403 Forbidden")
        self.assertNotIn("Access-Control-Allow-Origin", headers)
